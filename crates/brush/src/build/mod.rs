//! The level build: brushes to a scene the engine plays, as `migrate
//! levels` lays out converted levels, so that `scene::Level`, the walker
//! and the renderer read it the same way.
//!
//! - Each brush becomes a convex solid; subtract brushes cut earlier
//!   brushes of the same model (spec 6.6).
//! - Each face loses the parts inside another opaque brush of the same
//!   model. Of two coplanar faces facing the same way one is kept; facing
//!   each other, both go. Window, empty and sheet brushes are drawn from
//!   both sides (FN-007) and hide nothing; clip and hint brushes are not
//!   drawn, nor are brushes with none of Solid, Window and Empty (FN-009);
//!   sky faces are left out, so that the sky shows through.
//! - The world and each `func_model` get a mesh, one primitive per
//!   material. Models are placed at their `origin`, with their motions
//!   from the side file.
//! - Other entities become nodes with their key/value pairs in `extras`;
//!   `light` entities also get a point light.
//! - Positions turn from the map's axes (Z up, units) to the engine's
//!   (Y up, metres): (x, y, z) → (x, z, −y) × metres per unit, a rotation.
//! - The leak check floods the space from outside and reports the first
//!   entity it reaches. When some entity sits in enclosed space, the face
//!   sides that look into space no entity reaches are left out (FN-009).

mod entities;
mod faces;
mod input;
mod mesh;
mod motion;
mod outward;

use std::collections::BTreeMap;

use glam::Vec3;
use scene::{Image, Scene};

pub use faces::FaceCounts;

use crate::Level;
use crate::geometry::V3;
use crate::leak::{self, Flood, LeakCheck};

/// Metres per map unit: one unit is one centimetre (milestone 7,
/// decision 3).
pub const DEFAULT_METRES_PER_UNIT: f32 = 0.01;

/// Where the build gets a texture's image, by the name the faces use.
pub type Textures<'a> = dyn FnMut(&str) -> Option<Image> + 'a;

/// Settings of a build.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BuildOptions {
    /// Metres per map unit.
    pub metres_per_unit: f32,
    /// Edge of the leak check's cubes, in map units; `None` skips the check.
    pub leak_cell: Option<f64>,
}

impl Default for BuildOptions {
    fn default() -> Self {
        Self {
            metres_per_unit: DEFAULT_METRES_PER_UNIT,
            leak_cell: Some(leak::DEFAULT_CELL),
        }
    }
}

/// A built level.
#[derive(Debug, Clone, PartialEq)]
pub struct Built {
    /// The scene, ready for `Scene::to_glb` or `scene::Level::new`.
    pub scene: Scene,
    /// What the build counted.
    pub counts: FaceCounts,
    /// The leak check's result, unless it was skipped.
    pub leak: Option<LeakCheck>,
    /// Things the build changed or could not do, for the designer.
    pub warnings: Vec<String>,
}

/// A position from map axes and units to the engine's.
pub(crate) fn to_gltf(p: V3, metres_per_unit: f32) -> Vec3 {
    to_gltf_direction(p) * metres_per_unit
}

/// A direction from map axes to the engine's: (x, y, z) → (x, z, −y).
pub(crate) fn to_gltf_direction(p: V3) -> Vec3 {
    Vec3::new(p[0] as f32, p[2] as f32, -p[1] as f32)
}

/// The flood and leak check, when asked for.
fn check_leaks(input: &input::Input<'_>, cell: Option<f64>) -> (Option<Flood>, Option<LeakCheck>) {
    let Some(cell) = cell else {
        return (None, None);
    };
    let places: Vec<(usize, V3)> = input
        .level
        .map
        .entities
        .iter()
        .enumerate()
        .filter(|(_, e)| e.brushes.is_empty() && e.classname() != crate::map::keys::WORLD_CLASS)
        .filter_map(|(i, e)| Some((i, entities::origin(e)?)))
        .collect();
    let solids = faces::sealing_solids(input);
    match Flood::new(&solids, cell) {
        Some(mut flood) => {
            let check = flood.check(&places);
            let points: Vec<V3> = places.iter().map(|&(_, p)| p).collect();
            flood.inhabit(&points);
            (Some(flood), Some(check))
        }
        None => (None, Some(leak::check(&solids, &places, cell))),
    }
}

/// The build's messages from what it counted and found.
fn notes(level: &Level, counts: &FaceCounts, leak: Option<&LeakCheck>, warnings: &mut Vec<String>) {
    if counts.empty_brushes > 0 {
        warnings.push(format!(
            "{} brushes enclose no volume and were left out",
            counts.empty_brushes
        ));
    }
    if counts.unused_cutters > 0 {
        warnings.push(format!(
            "{} subtract brushes cut nothing",
            counts.unused_cutters
        ));
    }
    let Some(leak) = leak else {
        return;
    };
    if !leak.in_walls.is_empty() {
        warnings.push(format!("{} entities sit inside walls", leak.in_walls.len()));
    }
    if !leak.outside.is_empty() {
        warnings.push(format!(
            "{} entities sit outside all brushes",
            leak.outside.len()
        ));
    }
    if let Some(found) = &leak.leak {
        let class = level
            .map
            .entities
            .get(found.entity)
            .map_or("", |e| e.classname());
        warnings.push(format!(
            "the level leaks: the outside reaches entity {} ({class})",
            found.entity
        ));
    }
    if leak.enclosed == 0 {
        warnings.push(
            "no entity sits in enclosed space, so faces looking out of the level are kept"
                .to_owned(),
        );
    }
}

/// The models' motions from the side file.
fn animate(
    scene: &mut Scene,
    level: &Level,
    model_nodes: &BTreeMap<usize, usize>,
    numbers: &BTreeMap<usize, usize>,
    origins: &BTreeMap<usize, V3>,
    options: &BuildOptions,
    warnings: &mut Vec<String>,
) {
    let Some(extras) = &level.extras else {
        return;
    };
    let by_name: BTreeMap<String, (usize, usize, V3)> = model_nodes
        .iter()
        .filter_map(|(&entity, &node)| {
            let name = level
                .map
                .entities
                .get(entity)?
                .get(crate::map::keys::NAME_KEY)?
                .to_owned();
            Some((name, (node, *numbers.get(&entity)?, *origins.get(&entity)?)))
        })
        .collect();
    motion::animations(
        scene,
        &extras.models,
        &by_name,
        options.metres_per_unit,
        warnings,
    );
}

/// Builds `level`, taking texture images from `textures`.
pub fn build(level: &Level, textures: &mut Textures<'_>, options: &BuildOptions) -> Built {
    let input = input::Input::new(level);
    let mpu = options.metres_per_unit;
    let mut counts = FaceCounts::default();
    let mut warnings = Vec::new();
    let mut seen = faces::seen_faces(&input, &mut counts);
    let (flood, leak) = check_leaks(&input, options.leak_cell);
    if let Some(flood) = flood.filter(|_| leak.as_ref().is_some_and(|l| l.enclosed > 0)) {
        seen = outward::drop_outward(&input, &flood, seen, &mut counts);
    }
    counts.drawn_parts = seen.len();
    let mut scene = Scene::default();
    let numbers = entities::model_numbers(&input);
    let origins: BTreeMap<usize, V3> = numbers
        .keys()
        .filter_map(|&i| {
            Some((
                i,
                entities::origin(level.map.entities.get(i)?).unwrap_or_default(),
            ))
        })
        .collect();
    let meshes = mesh::MeshWriter::new(&mut scene, textures, mpu, &mut warnings).meshes(
        &input,
        &seen,
        |owner| match owner {
            faces::Owner::World => [0.0; 3],
            faces::Owner::Model(i) => origins.get(&i).copied().unwrap_or_default(),
        },
    );
    let model_nodes = entities::write_nodes(&mut scene, &input, &meshes, &numbers, mpu);
    animate(
        &mut scene,
        level,
        &model_nodes,
        &numbers,
        &origins,
        options,
        &mut warnings,
    );
    scene.extras = Some(entities::scene_extras(&input, mpu));
    notes(level, &counts, leak.as_ref(), &mut warnings);
    Built {
        scene,
        counts,
        leak,
        warnings,
    }
}
