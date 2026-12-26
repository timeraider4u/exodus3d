//! `migrate actors`: actors (`.act`) to glTF 2.0 binary (`.glb`).
//!
//! What goes into the file:
//!
//! - One node per bone, named as the bone, with its attachment as the
//!   node's rotation and translation (spec 5.4, 5.8). The bones form a
//!   glTF skin.
//! - The body's highest detail level as one skinned mesh, one primitive per
//!   material. Each vertex follows exactly one bone with weight 1
//!   (spec 5.8). Positions and normals are moved from their bones' frames
//!   into the rest pose, as glTF wants.
//! - One material per used material record, with its bitmap embedded as
//!   PNG (spec 5.3, 5.4).
//! - Each motion as an animation of the bone nodes, named as the motion
//!   (spec 5.5, 5.7, 5.10).
//!
//! Lower detail levels are not written; the report says so.

mod mesh;
mod motions;
mod skeleton;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use gltf_json as json;
use legacy_formats::DecodeNotes;
use legacy_formats::actor::{Actor, Body};
use legacy_formats::motion::Motion;

use crate::glb::{Glb, empty_node, new_glb};
use crate::input::{Inputs, RunError, check_scale, convert_each, read_limited};
use crate::report::{Format, Report};

/// Settings for one run.
#[derive(Debug, Clone)]
pub(crate) struct Options {
    /// A file, or a folder searched recursively.
    pub(crate) input: PathBuf,
    /// Where `.glb` files are written.
    pub(crate) output: PathBuf,
    /// Replace files that already exist.
    pub(crate) overwrite: bool,
    /// Metres per old unit.
    pub(crate) scale: f32,
}

/// Converts everything under `options.input`.
pub(crate) fn run(options: &Options) -> Result<Report, RunError> {
    check_scale(options.scale)?;
    let (inputs, mut output) = Inputs::open(&options.input, &options.output, options.overwrite)?;
    Ok(convert_each(
        &inputs,
        &mut output,
        "act",
        Format::Actor,
        "an actor",
        |file| convert(file, options.scale),
    ))
}

fn convert(file: &Path, scale: f32) -> Result<(Vec<u8>, DecodeNotes), String> {
    let data = read_limited(file)?;
    let actor = Actor::parse(&data).map_err(|e| e.to_string())?;
    let mut notes = actor.notes.clone();
    let bytes = write_actor(&actor, scale, &mut notes)?;
    Ok((bytes, notes))
}

/// The `.glb` file of an actor, with notes on what was left out.
fn write_actor(actor: &Actor, scale: f32, notes: &mut DecodeNotes) -> Result<Vec<u8>, String> {
    let body = actor
        .body
        .as_ref()
        .ok_or("the actor has no body, so there is nothing for its motions to move")?;
    ActorWriter {
        body,
        motions: &actor.motions,
        scale,
        notes,
        glb: new_glb(),
    }
    .write()
}

/// The state of one conversion; its parts are in the submodules.
struct ActorWriter<'a> {
    body: &'a Body,
    motions: &'a [Motion],
    scale: f32,
    notes: &'a mut DecodeNotes,
    glb: Glb,
}

impl ActorWriter<'_> {
    fn write(mut self) -> Result<Vec<u8>, String> {
        let skeleton = self.skeleton()?;
        let mut nodes = Vec::new();
        if let Some(mesh) = self.mesh(&skeleton)? {
            let skin = self.skin(&skeleton);
            nodes.push(self.glb.root.push(json::Node {
                name: Some("body".to_owned()),
                mesh: Some(mesh),
                skin: Some(skin),
                ..empty_node()
            }));
        } else {
            self.notes
                .warnings
                .push("the body has no triangles; only the bones are written".to_owned());
        }
        nodes.extend(skeleton.roots.iter().copied());
        self.animations(&skeleton)?;
        if self.body.levels.len() > 1 {
            self.notes.dropped.push(format!(
                "detail levels 1 to {}: only the highest detail is written",
                self.body.levels.len().saturating_sub(1)
            ));
        }
        let scene = self.glb.root.push(json::Scene {
            extensions: None,
            extras: None,
            name: Some("actor".to_owned()),
            nodes,
        });
        self.glb.root.scene = Some(scene);
        self.glb.finish()
    }
}
