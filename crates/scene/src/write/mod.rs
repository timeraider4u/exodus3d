//! Writing a [`Scene`] as a `.glb` file, so that what [`Scene::from_glb`]
//! reads comes back the same: nodes, meshes, materials with their images,
//! lights, skins, animations and every `extras`.

mod parts;

use serde_json::Value as Json;

use crate::error::SceneError;
use crate::glb::{Glb, empty_node, json, raw};
use crate::scene::{Light, LightKind, Node};
use crate::{Sampler, Scene, Transform};
use json::extensions::scene::khr_lights_punctual as lights;
use json::validation::Checked::Valid;

/// The glTF extension that carries lights.
const LIGHTS_EXTENSION: &str = "KHR_lights_punctual";

impl Scene {
    /// Encodes the scene as a glTF binary file whose asset names
    /// `generator`, the program that writes it. Images are embedded as PNG.
    /// The materials have no metal or shine, which this crate does not keep.
    ///
    /// A sky material ([`Material::sky`](crate::Material::sky)) gets
    /// `"sky": true` in its `extras`, which must then be a JSON object.
    pub fn to_glb(&self, generator: &str) -> Result<Vec<u8>, SceneError> {
        let mut w = Writer {
            glb: Glb::new(generator.to_owned()),
            textures: Vec::new(),
            images: Vec::new(),
        };
        for image in &self.images {
            let png = image.to_png().map_err(SceneError::Write)?;
            let index = w.glb.image(&png, image.name.clone());
            w.images.push(index);
        }
        for material in &self.materials {
            let written = w.material(material)?;
            w.glb.root.push(written);
        }
        for mesh in &self.meshes {
            let written = w.mesh(mesh)?;
            w.glb.root.push(written);
        }
        for node in &self.nodes {
            let written = node_json(node)?;
            w.glb.root.push(written);
        }
        for skin in &self.skins {
            let written = w.skin(skin)?;
            w.glb.root.push(written);
        }
        for animation in &self.animations {
            let written = w.animation(animation)?;
            w.glb.root.push(written);
        }
        if !self.lights.is_empty() {
            let lights = self
                .lights
                .iter()
                .map(light_json)
                .collect::<Result<_, _>>()?;
            w.glb.root.extensions_used.push(LIGHTS_EXTENSION.to_owned());
            w.glb.root.extensions = Some(json::extensions::Root {
                khr_lights_punctual: Some(json::extensions::root::KhrLightsPunctual { lights }),
            });
        }
        let shown = w.glb.root.push(json::Scene {
            extensions: None,
            extras: extras(self.extras.as_ref())?,
            name: None,
            nodes: self
                .roots
                .iter()
                .map(|&r| index(r))
                .collect::<Result<_, _>>()?,
        });
        w.glb.root.scene = Some(shown);
        w.glb.finish().map_err(SceneError::Write)
    }
}

/// What the writer keeps while it goes: the document and the images and
/// textures it holds.
struct Writer {
    glb: Glb,
    /// The embedded images, by index into [`Scene::images`].
    images: Vec<json::Index<json::Image>>,
    /// The textures written so far, each with its image and sampler.
    textures: Vec<(usize, Sampler, json::Index<json::Texture>)>,
}

/// A glTF index for position `i` of a list.
fn index<T>(i: usize) -> Result<json::Index<T>, SceneError> {
    u32::try_from(i)
        .map(json::Index::new)
        .map_err(|_| SceneError::Write("too many items for glTF".into()))
}

/// `value` as glTF `extras`, if there is one.
fn extras(value: Option<&Json>) -> Result<json::Extras, SceneError> {
    value.map_or(Ok(None), |v| raw(v).map_err(SceneError::Write))
}

fn node_json(node: &Node) -> Result<json::Node, SceneError> {
    let Transform {
        translation,
        rotation,
        scale,
    } = node.transform;
    let extensions = node
        .light
        .map(|light| {
            Ok::<_, SceneError>(json::extensions::scene::Node {
                khr_lights_punctual: Some(lights::KhrLightsPunctual {
                    light: index(light)?,
                }),
            })
        })
        .transpose()?;
    let children = if node.children.is_empty() {
        None
    } else {
        Some(
            node.children
                .iter()
                .map(|&c| index(c))
                .collect::<Result<_, _>>()?,
        )
    };
    Ok(json::Node {
        name: node.name.clone(),
        translation: Some(translation.to_array()),
        rotation: Some(json::scene::UnitQuaternion(rotation.to_array())),
        scale: Some(scale.to_array()),
        children,
        mesh: node.mesh.map(index).transpose()?,
        skin: node.skin.map(index).transpose()?,
        extensions,
        extras: extras(node.extras.as_ref())?,
        ..empty_node()
    })
}

fn light_json(light: &Light) -> Result<lights::Light, SceneError> {
    let (type_, spot) = match light.kind {
        LightKind::Point => (lights::Type::Point, None),
        LightKind::Directional => (lights::Type::Directional, None),
        LightKind::Spot {
            inner_cone,
            outer_cone,
        } => (
            lights::Type::Spot,
            Some(lights::Spot {
                inner_cone_angle: inner_cone,
                outer_cone_angle: outer_cone,
            }),
        ),
    };
    Ok(lights::Light {
        color: light.color.to_array(),
        extensions: None,
        extras: extras(light.extras.as_ref())?,
        intensity: light.intensity,
        name: light.name.clone(),
        range: light.range,
        spot,
        type_: Valid(type_),
    })
}

#[cfg(test)]
mod tests;
