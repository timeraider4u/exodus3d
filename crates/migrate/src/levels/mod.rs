//! `migrate levels`: compiled levels (`.bsp`) to glTF 2.0 binary (`.glb`).
//!
//! What goes into the file:
//!
//! - One node per model: the world, then each moving model at its rotation
//!   origin, with its faces as a mesh grouped by material (spec 4.6, 4.7,
//!   4.15). Sky faces are left out: the sky shows through them (spec 4.7).
//! - One material per texture and transparency, with the texture embedded
//!   as PNG (spec 4.11).
//! - Light entities as `KHR_lights_punctual` point lights (spec 4.17).
//! - Every other entity as a node at its origin, with its key/value pairs
//!   in `extras`; class definitions, the world entity and the sky settings
//!   in the scene's `extras` (spec 4.17, 4.18).
//! - Model motions as animations (spec 4.19, 5.10).
//!
//! The baked lightmaps, vertex lighting, the BSP tree, visibility and areas
//! are not written: the new engine rebuilds lighting from the lights and
//! builds its own spatial data. The report says how much was left out.

mod animation;
mod entities;
mod mesh;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use gltf_json as json;
use legacy_formats::bsp::Level;
use legacy_formats::{DecodeNotes, FileKind};
use serde_json::json as value;

use crate::glb::{Glb, empty_node, raw};
use crate::input::{Inputs, RunError, has_extension, read_limited, stem};
use crate::math::Vec3;
use crate::report::{Format, Item, Report};
use entities::{classes, model_entities, pairs};
use mesh::Alpha;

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

/// The default scale: one old unit is one centimetre. A character in the
/// sample game is 170 units tall (spec 4.1), so 1.7 m.
pub(crate) const DEFAULT_SCALE: f32 = 0.01;

/// Converts everything under `options.input`.
pub(crate) fn run(options: &Options) -> Result<Report, RunError> {
    if !(options.scale.is_finite() && options.scale > 0.0) {
        return Err(RunError(format!(
            "scale {} must be a positive number",
            options.scale
        )));
    }
    let (inputs, mut output) = Inputs::open(&options.input, &options.output, options.overwrite)?;
    let mut report = Report::default();
    for file in &inputs.files {
        let source = inputs.relative(file);
        if !has_extension(file, "bsp") {
            if inputs.single_file {
                report.push(Item::failed(
                    source,
                    Format::Unknown,
                    "not a compiled level (.bsp)".to_owned(),
                ));
            } else {
                report.skip(&source);
            }
            continue;
        }
        let item = match convert(file, options.scale) {
            Ok((bytes, notes)) => {
                let dir = output.target_dir(file);
                match output.write_file(&dir, &stem(file), "glb", &bytes) {
                    Ok(written) => Item::converted(source, Format::Level, written.path, notes),
                    Err(e) => Item::failed(source, Format::Level, e.0),
                }
            }
            Err(reason) => Item::failed(source, Format::Level, reason),
        };
        report.push(item);
    }
    Ok(report)
}

fn convert(file: &Path, scale: f32) -> Result<(Vec<u8>, DecodeNotes), String> {
    let data = read_limited(file)?;
    if FileKind::detect(&data).is_some() {
        return Err("this is not a compiled level".to_owned());
    }
    let level = Level::parse(&data).map_err(|e| e.to_string())?;
    let mut notes = DecodeNotes::default();
    if level.trailing_bytes > 0 {
        notes.warnings.push(format!(
            "{} bytes after the end chunk, ignored",
            level.trailing_bytes
        ));
    }
    let bytes = write_level(&level, scale, &mut notes)?;
    Ok((bytes, notes))
}

/// The `.glb` file of a level, with notes on what was left out.
fn write_level(level: &Level, scale: f32, notes: &mut DecodeNotes) -> Result<Vec<u8>, String> {
    LevelWriter::new(level, scale, notes).write()
}

/// The state of one conversion; its parts are in the submodules.
struct LevelWriter<'a> {
    level: &'a Level,
    scale: f32,
    notes: &'a mut DecodeNotes,
    glb: Glb,
    textures: HashMap<(u32, bool), json::Index<json::Texture>>,
    materials: HashMap<(u32, Alpha), json::Index<json::Material>>,
    sampler: Option<json::Index<json::texture::Sampler>>,
}

impl<'a> LevelWriter<'a> {
    fn new(level: &'a Level, scale: f32, notes: &'a mut DecodeNotes) -> Self {
        Self {
            level,
            scale,
            notes,
            glb: Glb::new(),
            textures: HashMap::new(),
            materials: HashMap::new(),
            sampler: None,
        }
    }

    fn write(mut self) -> Result<Vec<u8>, String> {
        let level = self.level;
        let model_entities = model_entities(level);
        let mut children = Vec::new();
        let mut model_nodes = BTreeMap::new();
        let mut sky_faces = 0usize;
        for (number, model) in level.models.iter().enumerate() {
            let number = u32::try_from(number).map_err(|_| "too many models".to_owned())?;
            let entity = model_entities.get(&number).copied();
            let name = match (number, entity.and_then(|e| e.get("%name%"))) {
                (0, _) => "world".to_owned(),
                (_, Some(name)) => name.to_owned(),
                (_, None) => format!("model {number}"),
            };
            let origin = if number == 0 { [0.0; 3] } else { model.origin };
            let (mesh, skipped) = self.model_mesh(&name, model.faces, origin)?;
            sky_faces = sky_faces.saturating_add(skipped);
            let extras = value!({
                "model": number,
                "entity": entity.map(pairs),
            });
            let node = self.glb.root.push(json::Node {
                name: Some(name),
                mesh,
                translation: (number != 0).then(|| self.scaled(origin)),
                extras: raw(&extras)?,
                ..empty_node()
            });
            model_nodes.insert(number, node);
            children.push(node);
        }
        if sky_faces > 0 {
            self.notes.dropped.push(format!(
                "{sky_faces} sky faces, which are not drawn: the sky shows through them"
            ));
        }

        let (entity_nodes, lights) = self.entities()?;
        children.extend(entity_nodes);
        self.animations(&model_nodes)?;

        let lit = level.faces.iter().filter(|f| f.lightmap.is_some()).count();
        if lit > 0 {
            self.notes.dropped.push(format!(
                "the baked lightmaps of {lit} faces: lighting is rebuilt from the {lights} lights"
            ));
        }
        self.notes
            .dropped
            .push("the BSP tree, visibility and areas, which the engine builds again".to_owned());

        let top = self.glb.root.push(json::Node {
            name: Some("level".to_owned()),
            children: Some(children),
            ..empty_node()
        });
        let scene_extras = self.scene_extras();
        let scene = self.glb.root.push(json::Scene {
            extensions: None,
            extras: raw(&scene_extras)?,
            name: Some("level".to_owned()),
            nodes: vec![top],
        });
        self.glb.root.scene = Some(scene);
        self.glb.finish()
    }

    pub(super) fn scaled(&self, p: Vec3) -> [f32; 3] {
        p.map(|c| c * self.scale)
    }

    fn scene_extras(&self) -> serde_json::Value {
        let level = self.level;
        let name = |t: &Option<u32>| {
            t.and_then(|t| level.textures.get(t as usize))
                .map(|t| t.name.clone())
        };
        let sides = ["top", "bottom", "left", "right", "front", "back"];
        let sky_textures: serde_json::Map<String, serde_json::Value> = sides
            .iter()
            .zip(&level.sky.textures)
            .map(|(side, t)| ((*side).to_owned(), value!(name(t))))
            .collect();
        value!({
            "source": "compiled level",
            "metres_per_unit": self.scale,
            "world": level.entities.first().map(pairs),
            "classes": classes(level),
            "sky": {
                "axis": level.sky.axis,
                "degrees_per_minute": level.sky.speed,
                "textures": sky_textures,
                "scale": level.sky.scale,
            },
        })
    }
}
