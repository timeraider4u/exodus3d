//! The parts of a scene that carry binary data: materials and their
//! textures, meshes, skins and animations.

use std::collections::BTreeMap;

use serde_json::Value as Json;

use super::{Writer, extras, index};
use crate::error::SceneError;
use crate::glb::{channel, json};
use crate::scene::Skin;
use crate::{AlphaMode, Animation, Interpolation, Keys, Material, Mesh, Primitive, TextureRef};
use json::accessor::Type;
use json::buffer::Target;
use json::mesh::Semantic;
use json::validation::Checked::Valid;

/// The key of a material's `extras` that marks a sky surface.
const SKY_KEY: &str = "sky";

impl Writer {
    pub(super) fn material(&mut self, m: &Material) -> Result<json::Material, SceneError> {
        let (alpha_mode, alpha_cutoff) = match m.alpha {
            AlphaMode::Opaque => (json::material::AlphaMode::Opaque, None),
            AlphaMode::Mask { cutoff } => (
                json::material::AlphaMode::Mask,
                Some(json::material::AlphaCutoff(cutoff)),
            ),
            AlphaMode::Blend => (json::material::AlphaMode::Blend, None),
        };
        let texture = m.texture.map(|t| self.texture(t)).transpose()?;
        Ok(json::Material {
            alpha_cutoff,
            alpha_mode: Valid(alpha_mode),
            double_sided: m.double_sided,
            name: m.name.clone(),
            pbr_metallic_roughness: json::material::PbrMetallicRoughness {
                base_color_factor: json::material::PbrBaseColorFactor(m.base_color.to_array()),
                base_color_texture: texture,
                metallic_factor: json::material::StrengthFactor(0.0),
                roughness_factor: json::material::StrengthFactor(1.0),
                metallic_roughness_texture: None,
                extensions: None,
                extras: None,
            },
            normal_texture: None,
            occlusion_texture: None,
            emissive_texture: None,
            emissive_factor: json::material::EmissiveFactor(m.emissive.to_array()),
            extensions: None,
            extras: extras(material_extras(m)?.as_ref())?,
        })
    }

    /// The texture for `t`, written the first time it is used.
    fn texture(&mut self, t: TextureRef) -> Result<json::texture::Info, SceneError> {
        let found = self
            .textures
            .iter()
            .find(|(image, sampler, _)| *image == t.image && *sampler == t.sampler);
        let index = if let Some(&(_, _, index)) = found {
            index
        } else {
            let source = *self.images.get(t.image).ok_or_else(|| {
                SceneError::Write(format!(
                    "a material uses image {}, which is missing",
                    t.image
                ))
            })?;
            let index = self.glb.texture_of(source, None, t.sampler);
            self.textures.push((t.image, t.sampler, index));
            index
        };
        Ok(json::texture::Info {
            index,
            tex_coord: t.tex_coord,
            extensions: None,
            extras: None,
        })
    }

    pub(super) fn mesh(&mut self, mesh: &Mesh) -> Result<json::Mesh, SceneError> {
        Ok(json::Mesh {
            extensions: None,
            extras: None,
            name: mesh.name.clone(),
            primitives: mesh
                .primitives
                .iter()
                .map(|p| self.primitive(p))
                .collect::<Result<_, _>>()?,
            weights: None,
        })
    }

    fn primitive(&mut self, p: &Primitive) -> Result<json::mesh::Primitive, SceneError> {
        if p.positions.is_empty() {
            return Err(SceneError::Write("a primitive has no vertices".into()));
        }
        let vertices = Some(Target::ArrayBuffer);
        let bounds = (p.min.to_array().to_vec(), p.max.to_array().to_vec());
        let mut attributes = BTreeMap::new();
        let mut add = |glb: &mut crate::glb::Glb, semantic, data: &[f32], type_, bounds| {
            let accessor = glb.accessor(data, p.positions.len(), type_, bounds, vertices);
            attributes.insert(Valid(semantic), accessor);
        };
        add(
            &mut self.glb,
            Semantic::Positions,
            p.positions.as_flattened(),
            Type::Vec3,
            Some(bounds),
        );
        add(
            &mut self.glb,
            Semantic::Normals,
            p.normals.as_flattened(),
            Type::Vec3,
            None,
        );
        add(
            &mut self.glb,
            Semantic::TexCoords(0),
            p.uvs.as_flattened(),
            Type::Vec2,
            None,
        );
        if p.is_skinned() {
            add(
                &mut self.glb,
                Semantic::Weights(0),
                p.weights.as_flattened(),
                Type::Vec4,
                None,
            );
            let joints = self.glb.joints_accessor(&p.joints);
            attributes.insert(Valid(Semantic::Joints(0)), joints);
        }
        Ok(json::mesh::Primitive {
            attributes,
            extensions: None,
            extras: None,
            indices: Some(self.glb.index_accessor(&p.indices)),
            material: p.material.map(index).transpose()?,
            mode: Valid(json::mesh::Mode::Triangles),
            targets: None,
        })
    }

    pub(super) fn skin(&mut self, skin: &Skin) -> Result<json::Skin, SceneError> {
        let matrices: Vec<f32> = skin
            .inverse_bind
            .iter()
            .flat_map(|m| m.to_cols_array())
            .collect();
        let inverse = self
            .glb
            .accessor(&matrices, skin.inverse_bind.len(), Type::Mat4, None, None);
        Ok(json::Skin {
            extensions: None,
            extras: None,
            inverse_bind_matrices: Some(inverse),
            joints: skin
                .joints
                .iter()
                .map(|&j| index(j))
                .collect::<Result<_, _>>()?,
            name: skin.name.clone(),
            skeleton: None,
        })
    }

    pub(super) fn animation(&mut self, a: &Animation) -> Result<json::Animation, SceneError> {
        use json::animation::Property;
        let mut samplers = Vec::new();
        let mut channels = Vec::new();
        for c in &a.channels {
            let (property, times, values, count, type_, interpolation) = match &c.keys {
                Keys::Translation(t) => {
                    let v = t.values.iter().flat_map(|v| v.to_array()).collect();
                    (
                        Property::Translation,
                        &t.times,
                        v,
                        t.values.len(),
                        Type::Vec3,
                        t.interpolation,
                    )
                }
                Keys::Rotation(t) => {
                    let v = t.values.iter().flat_map(|q| q.to_array()).collect();
                    (
                        Property::Rotation,
                        &t.times,
                        v,
                        t.values.len(),
                        Type::Vec4,
                        t.interpolation,
                    )
                }
                Keys::Scale(t) => {
                    let v = t.values.iter().flat_map(|v| v.to_array()).collect();
                    (
                        Property::Scale,
                        &t.times,
                        v,
                        t.values.len(),
                        Type::Vec3,
                        t.interpolation,
                    )
                }
            };
            let values: Vec<f32> = values;
            let input = self.glb.time_accessor(times);
            let output = self.glb.accessor(&values, count, type_, None, None);
            let sampler = json::animation::Sampler {
                extensions: None,
                extras: None,
                input,
                interpolation: Valid(match interpolation {
                    Interpolation::Step => json::animation::Interpolation::Step,
                    Interpolation::Linear => json::animation::Interpolation::Linear,
                    Interpolation::CubicSpline => json::animation::Interpolation::CubicSpline,
                }),
                output,
            };
            channels.push(channel(&mut samplers, sampler, index(c.node)?, property));
        }
        Ok(json::Animation {
            extensions: None,
            extras: extras(a.extras.as_ref())?,
            channels,
            name: a.name.clone(),
            samplers,
        })
    }
}

/// A material's `extras`, with the sky mark added for a sky surface.
fn material_extras(m: &Material) -> Result<Option<Json>, SceneError> {
    if !m.sky {
        return Ok(m.extras.clone());
    }
    let mut extras = m
        .extras
        .clone()
        .unwrap_or_else(|| Json::Object(Default::default()));
    let Json::Object(map) = &mut extras else {
        return Err(SceneError::Write(
            "a sky material's extras are not a JSON object".into(),
        ));
    };
    map.insert(SKY_KEY.to_owned(), Json::Bool(true));
    Ok(Some(extras))
}
