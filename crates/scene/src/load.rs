//! Reading a `.glb` file into a [`Scene`].

use glam::{Mat4, Quat, Vec3};
use serde_json::Value as Json;

use crate::animation::read_animation;
use crate::error::{SceneError, unsupported};
use crate::material::read_material;
use crate::mesh::{Mesh, read_primitive};
use crate::scene::{Light, LightKind, Node, Scene, Skin};
use crate::{Image, Transform};

impl Scene {
    /// Decodes a glTF binary file. Its buffer must be the file's binary
    /// chunk and its images embedded PNG files; external files are refused.
    pub fn from_glb(bytes: &[u8]) -> Result<Self, SceneError> {
        let gltf = gltf::Gltf::from_slice(bytes).map_err(|e| SceneError::Gltf(e.to_string()))?;
        let blob = gltf.blob.as_deref().unwrap_or_default();
        for buffer in gltf.buffers() {
            match buffer.source() {
                gltf::buffer::Source::Bin if buffer.length() <= blob.len() => {}
                gltf::buffer::Source::Bin => {
                    return Err(unsupported("the binary chunk is shorter than its buffer"));
                }
                gltf::buffer::Source::Uri(_) => {
                    return Err(unsupported("external buffers are not read"));
                }
            }
        }
        let images = gltf
            .images()
            .map(|image| read_image(&image, blob))
            .collect::<Result<_, _>>()?;
        let meshes = gltf
            .meshes()
            .map(|mesh| {
                Ok(Mesh {
                    name: mesh.name().map(str::to_owned),
                    primitives: mesh
                        .primitives()
                        .map(|p| read_primitive(&p, blob))
                        .collect::<Result<_, SceneError>>()?,
                })
            })
            .collect::<Result<_, SceneError>>()?;
        let skins = gltf
            .skins()
            .map(|s| read_skin(&s, blob))
            .collect::<Result<_, _>>()?;
        let animations = gltf
            .animations()
            .map(|a| read_animation(&a, blob))
            .collect::<Result<_, _>>()?;
        let lights = gltf
            .lights()
            .map(|l| l.map(|l| read_light(&l)).collect())
            .unwrap_or_default();
        let shown = gltf.default_scene().or_else(|| gltf.scenes().next());
        let mut scene = Self {
            nodes: gltf.nodes().map(|n| read_node(&n)).collect(),
            roots: shown
                .as_ref()
                .map(|s| s.nodes().map(|n| n.index()).collect())
                .unwrap_or_default(),
            meshes,
            materials: gltf.materials().map(|m| read_material(&m)).collect(),
            images,
            skins,
            animations,
            lights,
            extras: shown.as_ref().and_then(|s| extras(s.extras())),
        };
        link_parents(&mut scene.nodes);
        Ok(scene)
    }
}

/// Parses an `extras` value; extras that are not valid JSON are dropped.
pub(crate) fn extras(raw: &gltf::json::Extras) -> Option<Json> {
    raw.as_ref()
        .and_then(|r| serde_json::from_str(r.get()).ok())
}

fn read_node(node: &gltf::Node<'_>) -> Node {
    let (translation, rotation, scale) = node.transform().decomposed();
    Node {
        name: node.name().map(str::to_owned),
        transform: Transform {
            translation: Vec3::from(translation),
            rotation: Quat::from_array(rotation).normalize(),
            scale: Vec3::from(scale),
        },
        parent: None,
        children: node.children().map(|c| c.index()).collect(),
        mesh: node.mesh().map(|m| m.index()),
        skin: node.skin().map(|s| s.index()),
        light: node.light().map(|l| l.index()),
        extras: extras(node.extras()),
    }
}

fn link_parents(nodes: &mut [Node]) {
    let links: Vec<(usize, usize)> = nodes
        .iter()
        .enumerate()
        .flat_map(|(parent, n)| n.children.iter().map(move |&child| (child, parent)))
        .collect();
    for (child, parent) in links {
        if let Some(node) = nodes.get_mut(child) {
            node.parent = Some(parent);
        }
    }
}

fn read_image(image: &gltf::Image<'_>, blob: &[u8]) -> Result<Image, SceneError> {
    let index = image.index();
    let error = |reason: String| SceneError::Image { index, reason };
    let gltf::image::Source::View { view, mime_type } = image.source() else {
        return Err(error("external images are not read".into()));
    };
    if mime_type != "image/png" {
        return Err(error(format!("{mime_type} images are not read, only PNG")));
    }
    let bytes = view
        .offset()
        .checked_add(view.length())
        .and_then(|end| blob.get(view.offset()..end))
        .ok_or_else(|| error("the image data lies outside the buffer".into()))?;
    Image::from_png(image.name().map(str::to_owned), bytes).map_err(error)
}

fn read_skin(skin: &gltf::Skin<'_>, blob: &[u8]) -> Result<Skin, SceneError> {
    let joints: Vec<usize> = skin.joints().map(|j| j.index()).collect();
    let reader = skin.reader(|buffer| match buffer.source() {
        gltf::buffer::Source::Bin => Some(blob),
        gltf::buffer::Source::Uri(_) => None,
    });
    let inverse_bind: Vec<Mat4> = match reader.read_inverse_bind_matrices() {
        Some(m) => m.map(|m| Mat4::from_cols_array_2d(&m)).collect(),
        None => vec![Mat4::IDENTITY; joints.len()],
    };
    if inverse_bind.len() != joints.len() {
        return Err(unsupported("a skin's joint and matrix counts differ"));
    }
    Ok(Skin {
        name: skin.name().map(str::to_owned),
        joints,
        inverse_bind,
    })
}

fn read_light(light: &gltf::khr_lights_punctual::Light<'_>) -> Light {
    use gltf::khr_lights_punctual::Kind;
    let kind = match light.kind() {
        Kind::Point => LightKind::Point,
        Kind::Directional => LightKind::Directional,
        Kind::Spot {
            inner_cone_angle,
            outer_cone_angle,
        } => LightKind::Spot {
            inner_cone: inner_cone_angle,
            outer_cone: outer_cone_angle,
        },
    };
    Light {
        name: light.name().map(str::to_owned),
        color: Vec3::from(light.color()),
        intensity: light.intensity(),
        range: light.range(),
        kind,
        extras: extras(light.extras()),
    }
}
