//! The seen faces as meshes: one per model, one primitive per material,
//! with texture coordinates from the faces' Valve 220 axes.

use std::collections::BTreeMap;

use glam::{Vec3, Vec4};
use scene::{AlphaMode, Image, Material, Mesh, Primitive, Sampler, Scene, TextureRef};
use serde_json::json;

use crate::extras::{MAX_TRANSLUCENCY, face_flags};
use crate::geometry::{V3, dot, sub};

use super::faces::{FaceKey, Owner, SeenFace};
use super::input::Input;
use super::{Textures, to_gltf, to_gltf_direction};

/// Side of the square image drawn for a texture that cannot be found, in
/// pixels; it also sets that texture's scale.
const PLACEHOLDER_SIZE: u32 = 64;
/// Side of one square of the placeholder's checker pattern, in pixels.
const PLACEHOLDER_SQUARE: u32 = 8;
/// The placeholder's two colours, RGBA.
const PLACEHOLDER_COLOURS: [[u8; 4]; 2] = [[255, 0, 255, 255], [32, 32, 32, 255]];
/// The alpha below which a masked texture's pixel is not drawn.
const MASK_CUTOFF: f32 = 0.5;

/// How a material uses alpha: opaque, masked, or blended with an opacity
/// of 0–254.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Alpha {
    Opaque,
    Mask,
    Blend(u8),
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct MaterialKey {
    texture: String,
    alpha: Alpha,
    double_sided: bool,
}

/// A checker image for a missing texture.
fn placeholder(name: &str) -> Image {
    let side = PLACEHOLDER_SIZE as usize;
    let mut rgba = Vec::with_capacity(side * side * 4);
    for y in 0..PLACEHOLDER_SIZE {
        for x in 0..PLACEHOLDER_SIZE {
            let odd = ((x / PLACEHOLDER_SQUARE) + (y / PLACEHOLDER_SQUARE)) % 2;
            rgba.extend(PLACEHOLDER_COLOURS[odd as usize]);
        }
    }
    Image {
        name: Some(name.to_owned()),
        width: PLACEHOLDER_SIZE,
        height: PLACEHOLDER_SIZE,
        rgba,
    }
}

/// Builds the meshes, materials and images into `scene`.
pub(crate) struct MeshWriter<'s, 't> {
    pub(crate) scene: &'s mut Scene,
    pub(crate) textures: &'t mut Textures<'t>,
    pub(crate) metres_per_unit: f32,
    pub(crate) warnings: &'s mut Vec<String>,
    images: BTreeMap<String, usize>,
    materials: BTreeMap<MaterialKey, usize>,
}

impl<'s, 't> MeshWriter<'s, 't> {
    pub(crate) fn new(
        scene: &'s mut Scene,
        textures: &'t mut Textures<'t>,
        metres_per_unit: f32,
        warnings: &'s mut Vec<String>,
    ) -> Self {
        Self {
            scene,
            textures,
            metres_per_unit,
            warnings,
            images: BTreeMap::new(),
            materials: BTreeMap::new(),
        }
    }

    /// The image of a texture, loaded once; a placeholder when missing.
    fn image(&mut self, texture: &str) -> usize {
        if let Some(&i) = self.images.get(texture) {
            return i;
        }
        let image = (self.textures)(texture).unwrap_or_else(|| {
            self.warnings.push(format!(
                "texture {texture:?} was not found; it is drawn as a {PLACEHOLDER_SIZE} × {PLACEHOLDER_SIZE} checker"
            ));
            placeholder(texture)
        });
        self.scene.images.push(image);
        let index = self.scene.images.len() - 1;
        self.images.insert(texture.to_owned(), index);
        index
    }

    fn material(&mut self, key: &MaterialKey) -> usize {
        if let Some(&m) = self.materials.get(key) {
            return m;
        }
        let image = self.image(&key.texture);
        let (alpha, opacity) = match key.alpha {
            Alpha::Opaque => (AlphaMode::Opaque, 1.0),
            Alpha::Mask => (
                AlphaMode::Mask {
                    cutoff: MASK_CUTOFF,
                },
                1.0,
            ),
            Alpha::Blend(o) => (AlphaMode::Blend, f32::from(o) / MAX_TRANSLUCENCY as f32),
        };
        let short = key.texture.rsplit('/').next().unwrap_or(&key.texture);
        self.scene.materials.push(Material {
            name: Some(short.to_owned()),
            base_color: Vec4::new(1.0, 1.0, 1.0, opacity),
            texture: Some(TextureRef {
                image,
                sampler: Sampler::default(),
                tex_coord: 0,
            }),
            alpha,
            double_sided: key.double_sided,
            extras: Some(json!({ "texture": key.texture, "sky": false })),
            ..Material::default()
        });
        let index = self.scene.materials.len() - 1;
        self.materials.insert(key.clone(), index);
        index
    }

    fn key(input: &Input<'_>, face: &SeenFace) -> Option<MaterialKey> {
        let FaceKey { brush, face: f } = face.key;
        let source = input.brushes.get(brush)?;
        let line = source.brush.faces.get(f)?;
        let extras = source.faces.get(f).and_then(Option::as_ref);
        let alpha = match extras {
            Some(e) if e.flags & face_flags::TRANSPARENT != 0 => {
                if e.translucency >= MAX_TRANSLUCENCY {
                    Alpha::Mask
                } else {
                    Alpha::Blend(e.translucency.clamp(0.0, MAX_TRANSLUCENCY - 1.0) as u8)
                }
            }
            _ => Alpha::Opaque,
        };
        Some(MaterialKey {
            texture: line.texture.clone(),
            alpha,
            double_sided: face.double_sided,
        })
    }

    /// One mesh per owner of `faces`, placed relative to `origin(owner)`
    /// (in map units). Returns each owner's mesh index.
    pub(crate) fn meshes(
        &mut self,
        input: &Input<'_>,
        faces: &[SeenFace],
        origin: impl Fn(Owner) -> V3,
    ) -> BTreeMap<Owner, usize> {
        let mut batches: BTreeMap<Owner, BTreeMap<usize, Primitive>> = BTreeMap::new();
        for face in faces {
            let Some(key) = Self::key(input, face) else {
                continue;
            };
            let material = self.material(&key);
            let Some(image) = self.scene.images.get(self.images[&key.texture]) else {
                continue;
            };
            let (w, h) = (image.width.max(1) as f64, image.height.max(1) as f64);
            let Some(line) = input
                .brushes
                .get(face.key.brush)
                .and_then(|b| b.brush.faces.get(face.key.face))
            else {
                continue;
            };
            let primitive = batches
                .entry(face.owner)
                .or_default()
                .entry(material)
                .or_insert_with(|| Primitive {
                    material: Some(material),
                    min: Vec3::splat(f32::MAX),
                    max: Vec3::splat(f32::MIN),
                    ..Primitive::default()
                });
            let at = origin(face.owner);
            let normal = to_gltf_direction(face.normal).to_array();
            let base = u32::try_from(primitive.positions.len()).unwrap_or(u32::MAX);
            // Clockwise from the front; glTF wants counter-clockwise. The
            // change of axes is a rotation, so it keeps the winding.
            for &p in face.polygon.iter().rev() {
                // TrenchBroom's rule: u = dot(P, U ÷ scale) + offset, in pixels.
                let s = dot(p, line.u) / line.scale[0] + line.shift[0];
                let t = dot(p, line.v) / line.scale[1] + line.shift[1];
                let position = to_gltf(sub(p, at), self.metres_per_unit);
                primitive.min = primitive.min.min(position);
                primitive.max = primitive.max.max(position);
                primitive.positions.push(position.to_array());
                primitive.normals.push(normal);
                primitive.uvs.push([(s / w) as f32, (t / h) as f32]);
            }
            let n = u32::try_from(face.polygon.len()).unwrap_or(0);
            for i in 1..n.saturating_sub(1) {
                primitive.indices.extend([
                    base,
                    base.saturating_add(i),
                    base.saturating_add(i + 1),
                ]);
            }
        }
        let mut out = BTreeMap::new();
        for (owner, primitives) in batches {
            self.scene.meshes.push(Mesh {
                name: None,
                primitives: primitives.into_values().collect(),
            });
            out.insert(owner, self.scene.meshes.len() - 1);
        }
        out
    }
}
