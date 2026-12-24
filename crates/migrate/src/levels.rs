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

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use gltf_json as json;
use json::validation::Checked::Valid;
use json::validation::USize64;
use legacy_formats::bsp::{Entity, Level, Vec3, surface};
use legacy_formats::motion::{
    KeyList, ModelMotion, RotationInterpolation, TranslationInterpolation,
};
use legacy_formats::{DecodeNotes, FileKind};
use serde_json::json as value;

use crate::output::{Output, encode_png};
use crate::report::{Format, Item, Report};
use crate::textures::{RunError, read_limited, walk};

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

/// Candela per square metre of light range. Spec 4.17 says only that the
/// "light" value is an intensity used by the compiler; the engine rebuilds
/// lighting, so this only sets how bright the lights look in other tools.
/// The original value is kept in the light's `extras`.
const CANDELA_PER_SQUARE_METRE: f32 = 300.0;

/// Frames per second for motions that glTF cannot express directly.
const RESAMPLE_RATE: f32 = 30.0;

/// Converts everything under `options.input`.
pub(crate) fn run(options: &Options) -> Result<Report, RunError> {
    let input = fs::canonicalize(&options.input)
        .map_err(|e| RunError(format!("cannot open {}: {e}", options.input.display())))?;
    let single_file = input.is_file();
    let root = if single_file {
        input.parent().map(Path::to_path_buf).unwrap_or_default()
    } else {
        input.clone()
    };
    let guarded = if single_file {
        None
    } else {
        Some(input.as_path())
    };
    let mut output = Output::new(&options.output, &root, guarded, options.overwrite)
        .map_err(|e| RunError(e.0))?;
    let files = if single_file {
        vec![input.clone()]
    } else {
        walk(&input)?
    };
    if !(options.scale.is_finite() && options.scale > 0.0) {
        return Err(RunError(format!(
            "scale {} must be a positive number",
            options.scale
        )));
    }

    let mut report = Report::default();
    for file in &files {
        let source = file
            .strip_prefix(&root)
            .unwrap_or(file)
            .to_string_lossy()
            .into_owned();
        let is_bsp = file
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("bsp"));
        if !is_bsp {
            if single_file {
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
        let item = match convert(file, options) {
            Ok((bytes, notes)) => {
                let dir = output.target_dir(file);
                let stem = file
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_default();
                match output.write_file(&dir, &stem, "glb", &bytes) {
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

fn convert(file: &Path, options: &Options) -> Result<(Vec<u8>, DecodeNotes), String> {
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
    let bytes = LevelWriter::new(&level, options.scale, &mut notes).write()?;
    Ok((bytes, notes))
}

/// How a material lets the background through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Alpha {
    Opaque,
    /// Palette index 255 is cut out (spec 4.7, 4.11).
    Mask,
    /// See-through with this opacity, 0–254 (spec 4.7).
    Blend(u8),
}

/// One primitive being collected: vertices, normals, texture coordinates.
#[derive(Default)]
struct Batch {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

struct LevelWriter<'a> {
    level: &'a Level,
    scale: f32,
    notes: &'a mut DecodeNotes,
    root: json::Root,
    bin: Vec<u8>,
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
            root: json::Root::default(),
            bin: Vec::new(),
            textures: HashMap::new(),
            materials: HashMap::new(),
            sampler: None,
        }
    }

    fn write(mut self) -> Result<Vec<u8>, String> {
        let level = self.level;
        self.root.asset = json::Asset {
            generator: Some(format!("exodus3d migrate {}", env!("CARGO_PKG_VERSION"))),
            ..Default::default()
        };

        // Which textures are drawn with index 255 cut out (spec 4.11).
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
            let node = self.root.push(json::Node {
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

        let top = self.root.push(json::Node {
            name: Some("level".to_owned()),
            children: Some(children),
            ..empty_node()
        });
        let scene_extras = self.scene_extras();
        let scene = self.root.push(json::Scene {
            extensions: None,
            extras: raw(&scene_extras)?,
            name: Some("level".to_owned()),
            nodes: vec![top],
        });
        self.root.scene = Some(scene);
        self.finish()
    }

    fn scaled(&self, p: Vec3) -> [f32; 3] {
        p.map(|c| c * self.scale)
    }

    /// The mesh of one model, and how many sky faces it left out.
    fn model_mesh(
        &mut self,
        name: &str,
        (first, count): (u32, u32),
        origin: Vec3,
    ) -> Result<(Option<json::Index<json::Mesh>>, usize), String> {
        let level = self.level;
        let mut batches: BTreeMap<(u32, Alpha), Batch> = BTreeMap::new();
        let mut sky = 0usize;
        let first = first as usize;
        let faces = level
            .faces
            .get(first..first.saturating_add(count as usize))
            .ok_or("model faces outside the face list")?;
        for face in faces {
            let surface = level
                .surfaces
                .get(face.surface as usize)
                .ok_or("missing surface")?;
            if surface.flags & surface::SKY != 0 {
                sky = sky.saturating_add(1);
                continue;
            }
            let texture = level
                .textures
                .get(surface.texture as usize)
                .ok_or("missing texture")?;
            let alpha = if surface.flags & surface::TRANSPARENT == 0 {
                Alpha::Opaque
            } else if surface.opacity >= 255.0 {
                Alpha::Mask
            } else {
                // Opacity is 0–255 (spec 4.7); the cast saturates.
                Alpha::Blend(surface.opacity.clamp(0.0, 254.0) as u8)
            };
            let points = level.face_vertices(face).ok_or("missing vertices")?;
            let batch = batches.entry((surface.texture, alpha)).or_default();
            let base = u32::try_from(batch.positions.len()).map_err(|_| "mesh too large")?;
            // Stored clockwise from the front (spec 4.1); glTF wants
            // counter-clockwise, so the order is reversed.
            let ccw: Vec<Vec3> = points.iter().rev().copied().collect();
            let normal = newell_normal(&ccw).unwrap_or_else(|| {
                let plane = level.planes.get(face.plane as usize);
                let n = plane.map_or([0.0, 1.0, 0.0], |p| p.normal);
                if face.flipped { n.map(|c| -c) } else { n }
            });
            let (w, h) = (texture.width as f32, texture.height as f32);
            for p in &ccw {
                // Spec 4.7, texture coordinates.
                let u = dot(*p, surface.u_axis);
                let v = dot(*p, surface.v_axis);
                let s = u / surface.scale[0] + surface.shift[0];
                let t = v / surface.scale[1] + surface.shift[1];
                batch.uvs.push([s / w, t / h]);
                batch.positions.push(self.scaled(sub(*p, origin)));
                batch.normals.push(normal);
            }
            let n = u32::try_from(ccw.len()).map_err(|_| "face too large")?;
            for i in 1..n.saturating_sub(1) {
                batch.indices.extend([
                    base,
                    base.saturating_add(i),
                    base.saturating_add(i).saturating_add(1),
                ]);
            }
        }
        if batches.is_empty() {
            return Ok((None, sky));
        }
        let mut primitives = Vec::new();
        for ((texture, alpha), batch) in batches {
            let material = self.material(texture, alpha)?;
            primitives.push(self.primitive(&batch, material));
        }
        let mesh = self.root.push(json::Mesh {
            extensions: None,
            extras: None,
            name: Some(name.to_owned()),
            primitives,
            weights: None,
        });
        Ok((Some(mesh), sky))
    }

    fn primitive(
        &mut self,
        batch: &Batch,
        material: json::Index<json::Material>,
    ) -> json::mesh::Primitive {
        let (min, max) = bounds(&batch.positions);
        let positions = self.accessor(
            batch.positions.as_flattened(),
            batch.positions.len(),
            json::accessor::Type::Vec3,
            Some((min.to_vec(), max.to_vec())),
            Some(json::buffer::Target::ArrayBuffer),
        );
        let normals = self.accessor(
            batch.normals.as_flattened(),
            batch.normals.len(),
            json::accessor::Type::Vec3,
            None,
            Some(json::buffer::Target::ArrayBuffer),
        );
        let uvs = self.accessor(
            batch.uvs.as_flattened(),
            batch.uvs.len(),
            json::accessor::Type::Vec2,
            None,
            Some(json::buffer::Target::ArrayBuffer),
        );
        let indices = self.index_accessor(&batch.indices);
        let mut attributes = BTreeMap::new();
        attributes.insert(Valid(json::mesh::Semantic::Positions), positions);
        attributes.insert(Valid(json::mesh::Semantic::Normals), normals);
        attributes.insert(Valid(json::mesh::Semantic::TexCoords(0)), uvs);
        json::mesh::Primitive {
            attributes,
            extensions: None,
            extras: None,
            indices: Some(indices),
            material: Some(material),
            mode: Valid(json::mesh::Mode::Triangles),
            targets: None,
        }
    }

    fn material(
        &mut self,
        texture: u32,
        alpha: Alpha,
    ) -> Result<json::Index<json::Material>, String> {
        if let Some(&m) = self.materials.get(&(texture, alpha)) {
            return Ok(m);
        }
        let image = self.texture(texture, alpha != Alpha::Opaque)?;
        let info = self.level.textures.get(texture as usize);
        let name = info.map_or_else(|| format!("texture {texture}"), |t| t.name.clone());
        let (mode, cutoff, opacity) = match alpha {
            Alpha::Opaque => (json::material::AlphaMode::Opaque, None, 1.0),
            Alpha::Mask => (
                json::material::AlphaMode::Mask,
                Some(json::material::AlphaCutoff(0.5)),
                1.0,
            ),
            Alpha::Blend(o) => (json::material::AlphaMode::Blend, None, f32::from(o) / 255.0),
        };
        let extras = value!({ "texture": name, "sky": info.is_some_and(|t| t.flags & 1 != 0) });
        let material = self.root.push(json::Material {
            alpha_cutoff: cutoff,
            alpha_mode: Valid(mode),
            double_sided: false,
            name: Some(name),
            pbr_metallic_roughness: json::material::PbrMetallicRoughness {
                base_color_factor: json::material::PbrBaseColorFactor([1.0, 1.0, 1.0, opacity]),
                base_color_texture: Some(json::texture::Info {
                    index: image,
                    tex_coord: 0,
                    extensions: None,
                    extras: None,
                }),
                metallic_factor: json::material::StrengthFactor(0.0),
                roughness_factor: json::material::StrengthFactor(1.0),
                metallic_roughness_texture: None,
                extensions: None,
                extras: None,
            },
            normal_texture: None,
            occlusion_texture: None,
            emissive_texture: None,
            emissive_factor: json::material::EmissiveFactor([0.0; 3]),
            extensions: None,
            extras: raw(&extras)?,
        });
        self.materials.insert((texture, alpha), material);
        Ok(material)
    }

    /// A texture embedded as PNG; with `transparent`, palette index 255 is
    /// cut out (spec 4.11).
    fn texture(
        &mut self,
        texture: u32,
        transparent: bool,
    ) -> Result<json::Index<json::Texture>, String> {
        if let Some(&t) = self.textures.get(&(texture, transparent)) {
            return Ok(t);
        }
        let rgba = self
            .level
            .texture_rgba(texture, transparent)
            .ok_or("texture pixels missing")?;
        let png = encode_png(&rgba).map_err(|e| format!("cannot encode a texture: {e}"))?;
        let name = self
            .level
            .textures
            .get(texture as usize)
            .map(|t| t.name.clone());
        let view = self.view(&png, None);
        let image = self.root.push(json::Image {
            buffer_view: Some(view),
            mime_type: Some(json::image::MimeType("image/png".to_owned())),
            name: name.clone(),
            uri: None,
            extensions: None,
            extras: None,
        });
        let sampler = match self.sampler {
            Some(s) => s,
            None => {
                let s = self.root.push(json::texture::Sampler {
                    mag_filter: Some(Valid(json::texture::MagFilter::Linear)),
                    min_filter: Some(Valid(json::texture::MinFilter::LinearMipmapLinear)),
                    name: None,
                    wrap_s: Valid(json::texture::WrappingMode::Repeat),
                    wrap_t: Valid(json::texture::WrappingMode::Repeat),
                    extensions: None,
                    extras: None,
                });
                self.sampler = Some(s);
                s
            }
        };
        let t = self.root.push(json::Texture {
            name,
            sampler: Some(sampler),
            source: image,
            extensions: None,
            extras: None,
        });
        self.textures.insert((texture, transparent), t);
        Ok(t)
    }

    /// Entity nodes and lights (spec 4.17). Returns the nodes and the
    /// number of lights.
    fn entities(&mut self) -> Result<(Vec<json::Index<json::Node>>, usize), String> {
        let mut nodes = Vec::new();
        let mut lights = Vec::new();
        let mut no_origin = 0usize;
        for entity in self.level.entities.iter().skip(1) {
            let class = entity.class().unwrap_or_default();
            if class == "%Model%" || class == "%typedef%" {
                continue; // on the model nodes and in the scene extras
            }
            // Some classes have no place, such as controllers.
            let origin_text = entity.get("origin");
            let origin = origin_text.and_then(parse_vec3);
            if origin_text.is_some() && origin.is_none() {
                no_origin = no_origin.saturating_add(1);
            }
            let name = entity
                .get("%name%")
                .filter(|n| !n.is_empty())
                .unwrap_or(class)
                .to_owned();
            let mut extensions = None;
            if class.eq_ignore_ascii_case("light") || class.eq_ignore_ascii_case("spotlight") {
                let strength = entity
                    .get("light")
                    .and_then(|v| v.trim().parse::<f32>().ok())
                    .filter(|v| v.is_finite() && *v > 0.0)
                    .unwrap_or(300.0);
                let color = entity
                    .get("color")
                    .and_then(parse_vec3)
                    .map_or([1.0; 3], |c| c.map(|v| (v / 255.0).clamp(0.0, 1.0)));
                let range = strength * self.scale;
                let light = json::extensions::scene::khr_lights_punctual::Light {
                    color,
                    extensions: None,
                    extras: raw(&value!({ "light": strength, "style": entity.get("style") }))?,
                    intensity: CANDELA_PER_SQUARE_METRE * range * range,
                    name: Some(name.clone()),
                    range: Some(range),
                    spot: None,
                    type_: Valid(json::extensions::scene::khr_lights_punctual::Type::Point),
                };
                let index =
                    json::Index::new(u32::try_from(lights.len()).map_err(|_| "too many lights")?);
                lights.push(light);
                extensions = Some(json::extensions::scene::Node {
                    khr_lights_punctual: Some(
                        json::extensions::scene::khr_lights_punctual::KhrLightsPunctual {
                            light: index,
                        },
                    ),
                });
            }
            let extras = value!({ "classname": class, "pairs": pairs(entity) });
            nodes.push(self.root.push(json::Node {
                name: Some(name),
                translation: origin.map(|o| self.scaled(o)),
                extensions,
                extras: raw(&extras)?,
                ..empty_node()
            }));
        }
        if no_origin > 0 {
            self.notes.warnings.push(format!(
                "{no_origin} entities have an origin that cannot be read; they sit at the level's origin"
            ));
        }
        let count = lights.len();
        if !lights.is_empty() {
            self.root
                .extensions_used
                .push("KHR_lights_punctual".to_owned());
            self.root.extensions = Some(json::extensions::Root {
                khr_lights_punctual: Some(json::extensions::root::KhrLightsPunctual { lights }),
            });
        }
        Ok((nodes, count))
    }

    /// Model motions as animations (spec 4.19, 5.10).
    fn animations(
        &mut self,
        model_nodes: &BTreeMap<u32, json::Index<json::Node>>,
    ) -> Result<(), String> {
        let motions = match self.level.model_motions() {
            Ok(m) => m,
            Err(e) => {
                self.notes.warnings.push(format!(
                    "the model motions cannot be read, none were written: {e}"
                ));
                return Ok(());
            }
        };
        for ModelMotion { model, motion } in motions {
            let Some(&node) = model_nodes.get(&model) else {
                self.notes.warnings.push(format!(
                    "a motion for model {model}, which does not exist, was left out"
                ));
                continue;
            };
            let origin = self
                .level
                .models
                .get(model as usize)
                .map_or([0.0; 3], |m| m.origin);
            if motion.paths.len() > 1 {
                self.notes.warnings.push(format!(
                    "the motion of model {model} has {} paths; only the first moves a model",
                    motion.paths.len()
                ));
            }
            let Some(path) = motion.paths.first() else {
                continue;
            };
            let mut samplers = Vec::new();
            let mut channels = Vec::new();
            let mut looped = false;
            if let Some(keys) = &path.translation {
                looped |= keys.looped;
                let sampler = self.translation_sampler(keys, origin);
                channels.push(channel(
                    &mut samplers,
                    sampler,
                    node,
                    json::animation::Property::Translation,
                ));
            }
            if let Some(keys) = &path.rotation {
                looped |= keys.looped;
                let sampler = self.rotation_sampler(keys);
                channels.push(channel(
                    &mut samplers,
                    sampler,
                    node,
                    json::animation::Property::Rotation,
                ));
            }
            if channels.is_empty() {
                continue;
            }
            let name = self
                .root
                .nodes
                .get(node.value())
                .and_then(|n| n.name.clone());
            let extras = value!({ "model": model, "looped": looped, "motion": motion.name });
            self.root.push(json::Animation {
                extensions: None,
                extras: raw(&extras)?,
                channels,
                name,
                samplers,
            });
        }
        Ok(())
    }

    /// Translation keys, relative to the model's stored place (spec 4.19),
    /// made absolute by adding the model's origin.
    fn translation_sampler(
        &mut self,
        keys: &KeyList<[f32; 3], TranslationInterpolation>,
        origin: Vec3,
    ) -> json::animation::Sampler {
        let (times, values) = increasing(&keys.times, &keys.values, self.notes);
        let points: Vec<[f32; 3]> = values
            .iter()
            .map(|v| self.scaled(add(origin, *v)))
            .collect();
        let (interpolation, output): (_, Vec<[f32; 3]>) = match keys.interpolation {
            TranslationInterpolation::Linear => (json::animation::Interpolation::Linear, points),
            TranslationInterpolation::Hermite | TranslationInterpolation::HermiteZeroTangents => {
                let zero = keys.interpolation == TranslationInterpolation::HermiteZeroTangents;
                let tangents = if zero {
                    vec![[0.0; 3]; points.len()]
                } else {
                    hermite_tangents(&times, &points, keys.looped)
                };
                // glTF cubic spline: in-tangent, value, out-tangent per key.
                let mut out = Vec::with_capacity(points.len().saturating_mul(3));
                for (p, t) in points.iter().zip(&tangents) {
                    out.extend([*t, *p, *t]);
                }
                (json::animation::Interpolation::CubicSpline, out)
            }
        };
        let input = self.time_accessor(&times);
        let output = self.accessor(
            output.as_flattened(),
            output.len(),
            json::accessor::Type::Vec3,
            None,
            None,
        );
        json::animation::Sampler {
            extensions: None,
            extras: None,
            input,
            interpolation: Valid(interpolation),
            output,
        }
    }

    /// Rotation keys about the model's origin (spec 5.8, 5.10).
    fn rotation_sampler(
        &mut self,
        keys: &KeyList<[f32; 4], RotationInterpolation>,
    ) -> json::animation::Sampler {
        let (times, values) = increasing(&keys.times, &keys.values, self.notes);
        // Stored W, X, Y, Z (spec 5.8); each key turned to the side of the
        // one before it (spec 5.10).
        let mut quats: Vec<[f32; 4]> = Vec::with_capacity(values.len());
        for &[w, x, y, z] in &values {
            let mut q = normalize4([x, y, z, w]);
            if let Some(prev) = quats.last()
                && dot4(*prev, q) < 0.0
            {
                q = q.map(|c| -c);
            }
            quats.push(q);
        }
        let (times, quats) = match keys.interpolation {
            RotationInterpolation::Slerp => (times, quats),
            RotationInterpolation::Linear => {
                self.notes.warnings.push(
                    "a linear rotation channel is written as spherical; the speed between keys differs slightly"
                        .to_owned(),
                );
                (times, quats)
            }
            RotationInterpolation::Squad => resample_squad(&times, &quats),
        };
        let input = self.time_accessor(&times);
        let output = self.accessor(
            quats.as_flattened(),
            quats.len(),
            json::accessor::Type::Vec4,
            None,
            None,
        );
        json::animation::Sampler {
            extensions: None,
            extras: None,
            input,
            interpolation: Valid(json::animation::Interpolation::Linear),
            output,
        }
    }

    fn time_accessor(&mut self, times: &[f32]) -> json::Index<json::Accessor> {
        let min = times.first().copied().unwrap_or_default();
        let max = times.last().copied().unwrap_or_default();
        self.accessor(
            times,
            times.len(),
            json::accessor::Type::Scalar,
            Some((vec![min], vec![max])),
            None,
        )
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

    /// Adds `bytes` to the binary chunk, 4-byte aligned.
    fn view(
        &mut self,
        bytes: &[u8],
        target: Option<json::buffer::Target>,
    ) -> json::Index<json::buffer::View> {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        let offset = self.bin.len();
        self.bin.extend_from_slice(bytes);
        self.root.push(json::buffer::View {
            buffer: json::Index::new(0),
            byte_length: USize64::from(bytes.len()),
            byte_offset: Some(USize64::from(offset)),
            byte_stride: None,
            name: None,
            target: target.map(Valid),
            extensions: None,
            extras: None,
        })
    }

    fn accessor(
        &mut self,
        data: &[f32],
        count: usize,
        type_: json::accessor::Type,
        bounds: Option<(Vec<f32>, Vec<f32>)>,
        target: Option<json::buffer::Target>,
    ) -> json::Index<json::Accessor> {
        let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes, target);
        let (min, max) = bounds.map_or((None, None), |(a, b)| (Some(value!(a)), Some(value!(b))));
        self.root.push(json::Accessor {
            buffer_view: Some(view),
            byte_offset: None,
            count: USize64::from(count),
            component_type: Valid(json::accessor::GenericComponentType(
                json::accessor::ComponentType::F32,
            )),
            extensions: None,
            extras: None,
            type_: Valid(type_),
            min,
            max,
            name: None,
            normalized: false,
            sparse: None,
        })
    }

    fn index_accessor(&mut self, indices: &[u32]) -> json::Index<json::Accessor> {
        let bytes: Vec<u8> = indices.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes, Some(json::buffer::Target::ElementArrayBuffer));
        self.root.push(json::Accessor {
            buffer_view: Some(view),
            byte_offset: None,
            count: USize64::from(indices.len()),
            component_type: Valid(json::accessor::GenericComponentType(
                json::accessor::ComponentType::U32,
            )),
            extensions: None,
            extras: None,
            type_: Valid(json::accessor::Type::Scalar),
            min: None,
            max: None,
            name: None,
            normalized: false,
            sparse: None,
        })
    }

    /// The `.glb` container: header, JSON chunk, binary chunk.
    fn finish(mut self) -> Result<Vec<u8>, String> {
        while !self.bin.len().is_multiple_of(4) {
            self.bin.push(0);
        }
        self.root.buffers.push(json::Buffer {
            byte_length: USize64::from(self.bin.len()),
            name: None,
            uri: None,
            extensions: None,
            extras: None,
        });
        let mut text = serde_json::to_vec(&self.root).map_err(|e| e.to_string())?;
        while !text.len().is_multiple_of(4) {
            text.push(b' ');
        }
        let total = 12usize
            .saturating_add(8)
            .saturating_add(text.len())
            .saturating_add(8)
            .saturating_add(self.bin.len());
        let length =
            |n: usize| u32::try_from(n).map_err(|_| "the level is too large for .glb".to_owned());
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&length(total)?.to_le_bytes());
        out.extend_from_slice(&length(text.len())?.to_le_bytes());
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(&text);
        out.extend_from_slice(&length(self.bin.len())?.to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&self.bin);
        Ok(out)
    }
}

fn empty_node() -> json::Node {
    json::Node {
        camera: None,
        children: None,
        extensions: None,
        extras: None,
        matrix: None,
        mesh: None,
        name: None,
        rotation: None,
        scale: None,
        translation: None,
        skin: None,
        weights: None,
    }
}

fn channel(
    samplers: &mut Vec<json::animation::Sampler>,
    sampler: json::animation::Sampler,
    node: json::Index<json::Node>,
    property: json::animation::Property,
) -> json::animation::Channel {
    let index = json::Index::push(samplers, sampler);
    json::animation::Channel {
        sampler: index,
        target: json::animation::Target {
            extensions: None,
            extras: None,
            node,
            path: Valid(property),
        },
        extensions: None,
        extras: None,
    }
}

fn raw(value: &serde_json::Value) -> Result<json::Extras, String> {
    serde_json::value::to_raw_value(value)
        .map(Some)
        .map_err(|e| e.to_string())
}

/// The entity's pairs as `[key, value]` lists, in stored order: keys may
/// repeat, so an object would lose some.
fn pairs(entity: &Entity) -> serde_json::Value {
    entity.pairs.iter().map(|(k, v)| value!([k, v])).collect()
}

/// The `%Model%` entity of each model number (spec 4.17).
fn model_entities(level: &Level) -> HashMap<u32, &Entity> {
    level
        .entities
        .iter()
        .filter(|e| e.class() == Some("%Model%"))
        .filter_map(|e| Some((e.get("Model")?.trim().parse().ok()?, e)))
        .collect()
}

/// Class definitions (spec 4.17): each `%typedef%` entity's fields with
/// their types and defaults.
fn classes(level: &Level) -> serde_json::Value {
    let mut out = serde_json::Map::new();
    for e in level
        .entities
        .iter()
        .filter(|e| e.class() == Some("%typedef%"))
    {
        let Some(name) = e.get("%typename%") else {
            continue;
        };
        let mut fields = Vec::new();
        let mut pairs = e.pairs.iter().peekable();
        while let Some((key, kind)) = pairs.next() {
            if key.starts_with('%') || key.eq_ignore_ascii_case("classname") {
                continue;
            }
            let default = pairs
                .next_if(|(k, _)| k == "%defaultvalue%")
                .map(|(_, v)| v.clone());
            fields.push(value!({ "name": key, "type": kind, "default": default }));
        }
        out.insert(name.to_owned(), value!(fields));
    }
    serde_json::Value::Object(out)
}

/// Keeps only keys whose time is later than the one before, as glTF needs.
fn increasing<T: Copy>(times: &[f32], values: &[T], notes: &mut DecodeNotes) -> (Vec<f32>, Vec<T>) {
    let mut t_out: Vec<f32> = Vec::with_capacity(times.len());
    let mut v_out = Vec::with_capacity(values.len());
    let mut dropped = 0usize;
    for (&t, &v) in times.iter().zip(values) {
        if t_out.last().is_some_and(|&last| t <= last) {
            dropped = dropped.saturating_add(1);
            continue;
        }
        t_out.push(t);
        v_out.push(v);
    }
    if dropped > 0 {
        notes.warnings.push(format!(
            "{dropped} motion keys repeat the time of the key before and were left out"
        ));
    }
    (t_out, v_out)
}

/// Tangents per second for spec 5.10's Hermite rule, in the form glTF's
/// cubic spline wants. Spec 5.10 scales each tangent by the length of the
/// segment it is used in; divided by that length, the in- and out-tangent
/// of a key are the same: (Pᵢ₊₁ − Pᵢ₋₁) / (tᵢ₊₁ − tᵢ₋₁).
fn hermite_tangents(times: &[f32], points: &[[f32; 3]], looped: bool) -> Vec<[f32; 3]> {
    let n = points.len();
    let mut out = vec![[0.0; 3]; n];
    if n < 2 {
        return out;
    }
    let last = n.saturating_sub(1);
    let at = |i: usize| {
        (
            times.get(i).copied().unwrap_or_default(),
            points.get(i).copied().unwrap_or_default(),
        )
    };
    for (i, slot) in out.iter_mut().enumerate() {
        let ends = i == 0 || i == last;
        let (prev, next) = if ends && looped && n >= 3 {
            // A closed loop: key n−2 comes before key 0 and key 1 after
            // the last key (spec 5.10; see SPEC_QUESTIONS.md Q-001).
            let period = at(last).0 - at(0).0;
            let (tp, pp) = at(last.saturating_sub(1));
            let (t1, p1) = at(1);
            if i == 0 {
                ((tp - period, pp), (t1, p1))
            } else {
                ((tp, pp), (t1 + period, p1))
            }
        } else if i == 0 {
            (at(0), at(1))
        } else if i == last {
            (at(last.saturating_sub(1)), at(last))
        } else {
            (at(i.saturating_sub(1)), at(i.saturating_add(1)))
        };
        let span = next.0 - prev.0;
        if span > 0.0 {
            *slot = sub(next.1, prev.1).map(|c| c / span);
        }
    }
    out
}

/// Spec 5.10's squad rule sampled at a fixed rate, since glTF has no squad.
fn resample_squad(times: &[f32], quats: &[[f32; 4]]) -> (Vec<f32>, Vec<[f32; 4]>) {
    let (Some(&start), Some(&end)) = (times.first(), times.last()) else {
        return (Vec::new(), Vec::new());
    };
    let n = quats.len();
    let corner = |i: usize| -> [f32; 4] {
        let q = quats.get(i).copied().unwrap_or([0.0, 0.0, 0.0, 1.0]);
        let prev = quats.get(i.saturating_sub(1)).copied().unwrap_or(q);
        let next = quats.get(i.saturating_add(1)).copied().unwrap_or(q);
        let inv = conjugate(q);
        let a = log_q(mul_q(inv, prev));
        let b = log_q(mul_q(inv, next));
        let sum = [
            (a[0] + b[0]) / -4.0,
            (a[1] + b[1]) / -4.0,
            (a[2] + b[2]) / -4.0,
        ];
        mul_q(q, exp_q(sum))
    };
    let corners: Vec<[f32; 4]> = (0..n).map(corner).collect();
    let mut out_t = Vec::new();
    let mut out_q = Vec::new();
    let steps = ((end - start) * RESAMPLE_RATE).ceil().max(1.0) as u32;
    for step in 0..=steps {
        let t = (start + step as f32 / RESAMPLE_RATE).min(end);
        let i = times
            .windows(2)
            .position(|w| matches!(w, [a, b] if t >= *a && t <= *b))
            .unwrap_or(0);
        let (t0, t1) = (
            times.get(i).copied().unwrap_or(t),
            times.get(i.saturating_add(1)).copied().unwrap_or(t),
        );
        let s = if t1 > t0 { (t - t0) / (t1 - t0) } else { 0.0 };
        let get = |v: &[[f32; 4]], k: usize| v.get(k).copied().unwrap_or([0.0, 0.0, 0.0, 1.0]);
        let q = slerp(
            slerp(get(quats, i), get(quats, i.saturating_add(1)), s),
            slerp(get(&corners, i), get(&corners, i.saturating_add(1)), s),
            2.0 * s * (1.0 - s),
        );
        if out_t.last().is_some_and(|&last: &f32| t <= last) {
            continue;
        }
        out_t.push(t);
        out_q.push(normalize4(q));
    }
    (out_t, out_q)
}

// Quaternions here are X, Y, Z, W.
fn mul_q([ax, ay, az, aw]: [f32; 4], [bx, by, bz, bw]: [f32; 4]) -> [f32; 4] {
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

fn conjugate([x, y, z, w]: [f32; 4]) -> [f32; 4] {
    [-x, -y, -z, w]
}

fn log_q([x, y, z, w]: [f32; 4]) -> [f32; 3] {
    let len = (x * x + y * y + z * z).sqrt();
    if len < 1e-9 {
        return [0.0; 3];
    }
    let angle = len.atan2(w);
    [x / len * angle, y / len * angle, z / len * angle]
}

fn exp_q([x, y, z]: [f32; 3]) -> [f32; 4] {
    let angle = (x * x + y * y + z * z).sqrt();
    if angle < 1e-9 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let s = angle.sin() / angle;
    [x * s, y * s, z * s, angle.cos()]
}

/// Along the arc between the two quaternions as they are (spec 5.10).
fn slerp(a: [f32; 4], b: [f32; 4], s: f32) -> [f32; 4] {
    let d = dot4(a, b).clamp(-1.0, 1.0);
    let angle = d.acos();
    if angle.abs() < 1e-6 {
        return a;
    }
    let sin = angle.sin();
    let (wa, wb) = (((1.0 - s) * angle).sin() / sin, (s * angle).sin() / sin);
    [
        a[0] * wa + b[0] * wb,
        a[1] * wa + b[1] * wb,
        a[2] * wa + b[2] * wb,
        a[3] * wa + b[3] * wb,
    ]
}

fn dot4(a: [f32; 4], b: [f32; 4]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3]
}

fn normalize4(q: [f32; 4]) -> [f32; 4] {
    let len = dot4(q, q).sqrt();
    if len > 0.0 {
        q.map(|c| c / len)
    } else {
        [0.0, 0.0, 0.0, 1.0]
    }
}

fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// The unit normal of a polygon by Newell's method, pointing to the side
/// from which the vertices run counter-clockwise.
fn newell_normal(points: &[Vec3]) -> Option<Vec3> {
    let mut n = [0.0f32; 3];
    for (i, a) in points.iter().enumerate() {
        let b = points.get(i.saturating_add(1)).or(points.first())?;
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    let len = dot(n, n).sqrt();
    (len > 1e-12).then(|| n.map(|c| c / len))
}

fn bounds(points: &[[f32; 3]]) -> ([f32; 3], [f32; 3]) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for p in points {
        for k in 0..3 {
            min[k] = min[k].min(p[k]);
            max[k] = max[k].max(p[k]);
        }
    }
    (min, max)
}

/// Three numbers separated by spaces (spec 4.17, types "point" and
/// "color").
fn parse_vec3(text: &str) -> Option<Vec3> {
    let mut parts = text
        .split_whitespace()
        .map(|w| w.parse::<f32>().ok().filter(|v| v.is_finite()));
    let v = [parts.next()??, parts.next()??, parts.next()??];
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hermite_tangents_match_the_spec_rule() {
        // Evenly spaced keys: the tangent is the central difference.
        let times = [0.0, 1.0, 2.0];
        let points = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [4.0, 0.0, 0.0]];
        let t = hermite_tangents(&times, &points, false);
        assert_eq!(t[0], [1.0, 0.0, 0.0]);
        assert_eq!(t[1], [2.0, 0.0, 0.0]);
        assert_eq!(t[2], [3.0, 0.0, 0.0]);
    }

    #[test]
    fn clockwise_faces_get_a_normal_towards_the_viewer() {
        // Spec 4.1: clockwise when seen from the front. This floor is
        // clockwise seen from above; reversed, its normal is +Y.
        let floor: [Vec3; 4] = [
            [-64.0, 0.0, -64.0],
            [64.0, 0.0, -64.0],
            [64.0, 0.0, 64.0],
            [-64.0, 0.0, 64.0],
        ];
        let ccw: Vec<Vec3> = floor.iter().rev().copied().collect();
        assert_eq!(newell_normal(&ccw), Some([0.0, 1.0, 0.0]));
    }

    #[test]
    fn newell_normal_points_to_the_counter_clockwise_side() {
        let square = [
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ];
        assert_eq!(newell_normal(&square), Some([0.0, 0.0, 1.0]));
    }

    #[test]
    fn squad_through_equal_keys_stays_put() {
        let q = [0.0, 0.0, 0.0, 1.0];
        let (t, v) = resample_squad(&[0.0, 1.0], &[q, q]);
        assert_eq!(t.len(), 31);
        assert!(v.iter().all(|r| (r[3] - 1.0).abs() < 1e-6));
    }

    #[test]
    fn points_need_three_numbers() {
        assert_eq!(parse_vec3("1 2 3"), Some([1.0, 2.0, 3.0]));
        assert_eq!(parse_vec3("1 2"), None);
        assert_eq!(parse_vec3("1 nan 2"), None);
    }
}
