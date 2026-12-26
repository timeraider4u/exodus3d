//! The crystal model: an eight-sided double pyramid that glows.

use runtime::glam::Vec3;
use runtime::scene::{Material, Mesh, Node, Primitive, Scene, Transform};

/// Half a crystal's drawn height, and half its width.
const DRAWN: (f32, f32) = (0.3, 0.18);
/// A crystal's colour, which it also glows with.
const COLOR: Vec3 = Vec3::new(0.25, 0.95, 0.85);

/// The crystal model: an eight-sided double pyramid that glows.
#[must_use]
pub fn crystal_scene() -> Scene {
    let (h, w) = DRAWN;
    let tips = [Vec3::Y * h, Vec3::NEG_Y * h];
    let ring = [Vec3::X, Vec3::NEG_Z, Vec3::NEG_X, Vec3::Z].map(|d| d * w);
    let mut primitive = Primitive {
        material: Some(0),
        min: Vec3::new(-w, -h, -w),
        max: Vec3::new(w, h, w),
        ..Primitive::default()
    };
    for (i, &a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        // Counter-clockwise from outside: up for the top, down for the bottom.
        for corners in [[tips[0], a, b], [tips[1], b, a]] {
            let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
            let base = primitive.positions.len() as u32;
            for p in corners {
                primitive.positions.push(p.to_array());
                primitive.normals.push(normal.normalize().to_array());
                primitive.uvs.push([0.0; 2]);
            }
            primitive.indices.extend([base, base + 1, base + 2]);
        }
    }
    Scene {
        nodes: vec![Node {
            name: Some("crystal".to_owned()),
            transform: Transform::default(),
            parent: None,
            children: Vec::new(),
            mesh: Some(0),
            skin: None,
            light: None,
            extras: None,
        }],
        roots: vec![0],
        meshes: vec![Mesh {
            name: Some("crystal".to_owned()),
            primitives: vec![primitive],
        }],
        materials: vec![Material {
            name: Some("crystal".to_owned()),
            base_color: COLOR.extend(1.0),
            emissive: COLOR,
            ..Material::default()
        }],
        ..Scene::default()
    }
}

#[cfg(test)]
mod tests {
    use runtime::glam::Vec4;

    use super::*;

    #[test]
    fn the_crystal_model_is_closed_and_faces_outwards() {
        let scene = crystal_scene();
        let p = &scene.meshes[0].primitives[0];
        assert_eq!(p.indices.len(), 8 * 3);
        for t in p.indices.chunks(3) {
            let a = Vec3::from(p.positions[t[0] as usize]);
            let n = Vec3::from(p.normals[t[0] as usize]);
            assert!(a.dot(n) > 0.0);
        }
        assert_eq!(Vec4::from((COLOR, 1.0)), scene.materials[0].base_color);
    }
}
