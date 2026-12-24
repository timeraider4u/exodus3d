//! Model meshes and their materials and textures (spec 4.6, 4.7, 4.11).

use std::collections::BTreeMap;

use gltf_json as json;
use json::validation::Checked::Valid;
use legacy_formats::bsp::surface;
use serde_json::json as value;

use super::LevelWriter;
use crate::glb::raw;
use crate::math::{Vec3, bounds, dot, newell_normal, sub};
use crate::output::encode_png;

/// How a material lets the background through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum Alpha {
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

impl LevelWriter<'_> {
    /// The mesh of one model, and how many sky faces it left out.
    pub(super) fn model_mesh(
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
        let mesh = self.glb.root.push(json::Mesh {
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
        let positions = self.glb.accessor(
            batch.positions.as_flattened(),
            batch.positions.len(),
            json::accessor::Type::Vec3,
            Some((min.to_vec(), max.to_vec())),
            Some(json::buffer::Target::ArrayBuffer),
        );
        let normals = self.glb.accessor(
            batch.normals.as_flattened(),
            batch.normals.len(),
            json::accessor::Type::Vec3,
            None,
            Some(json::buffer::Target::ArrayBuffer),
        );
        let uvs = self.glb.accessor(
            batch.uvs.as_flattened(),
            batch.uvs.len(),
            json::accessor::Type::Vec2,
            None,
            Some(json::buffer::Target::ArrayBuffer),
        );
        let indices = self.glb.index_accessor(&batch.indices);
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
        let material = self.glb.root.push(json::Material {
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
        let view = self.glb.view(&png, None);
        let image = self.glb.root.push(json::Image {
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
                let s = self.glb.root.push(json::texture::Sampler {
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
        let t = self.glb.root.push(json::Texture {
            name,
            sampler: Some(sampler),
            source: image,
            extensions: None,
            extras: None,
        });
        self.textures.insert((texture, transparent), t);
        Ok(t)
    }
}
