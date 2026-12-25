use scene::glam::Vec3;

/// The most lights that light one draw. Each draw takes the strongest of
/// the lights that reach its box.
pub const MAX_LIGHTS_PER_DRAW: usize = 16;

/// A light without a range reaches as far as it is brighter than one
/// candela divided by this.
const RANGE_CUTOFF: f32 = 256.0;

/// A point light for one frame (requirement 7.4): from a level, or moved
/// by the game every frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointLight {
    /// World position, in metres.
    pub position: Vec3,
    /// Linear RGB colour.
    pub color: Vec3,
    /// Luminous intensity in candela, as in glTF.
    pub intensity: f32,
    /// Distance beyond which the light has no effect, in metres. The light
    /// fades smoothly to zero there.
    pub range: f32,
    /// Whether the light falls on level geometry; when not, it lights only
    /// actors and other models (requirement 7.4).
    pub lights_world: bool,
}

impl PointLight {
    /// A point light from a scene light placed at `position`. Lights
    /// without a range get one where they fall to 1/256 of a candela.
    #[must_use]
    pub fn from_scene(light: &scene::Light, position: Vec3) -> Self {
        let range = light
            .range
            .unwrap_or_else(|| (light.intensity.max(0.0) * RANGE_CUTOFF).sqrt());
        Self {
            position,
            color: light.color,
            intensity: light.intensity,
            range,
            lights_world: true,
        }
    }

    /// Every light the scene places, as point lights.
    #[must_use]
    pub fn all_in(scene: &scene::Scene) -> Vec<Self> {
        scene
            .placed_lights()
            .iter()
            .filter_map(|p| Some(Self::from_scene(scene.lights.get(p.light)?, p.position)))
            .collect()
    }
}

/// Picks up to `max` lights that reach the box `min`–`max_corner`, the
/// strongest first, judged by their intensity at the box's nearest point.
pub(crate) fn select(
    lights: &[PointLight],
    min: Vec3,
    max_corner: Vec3,
    is_world: bool,
    max: usize,
    out: &mut Vec<usize>,
) {
    out.clear();
    let mut scored: Vec<(f32, usize)> = lights
        .iter()
        .enumerate()
        .filter(|(_, l)| l.lights_world || !is_world)
        .filter_map(|(i, l)| {
            let nearest = l.position.clamp(min, max_corner);
            let d2 = nearest.distance_squared(l.position);
            (d2 < l.range * l.range && l.intensity > 0.0).then(|| {
                let brightness = l.intensity * l.color.max_element() / d2.max(0.01);
                (brightness, i)
            })
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    out.extend(scored.into_iter().take(max).map(|(_, i)| i));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(x: f32, intensity: f32, range: f32) -> PointLight {
        PointLight {
            position: Vec3::new(x, 0.0, 0.0),
            color: Vec3::ONE,
            intensity,
            range,
            lights_world: true,
        }
    }

    #[test]
    fn picks_lights_in_range_strongest_first() {
        let lights = [
            light(5.0, 100.0, 2.0),  // out of range of the box
            light(2.0, 100.0, 3.0),  // 1 m from the box
            light(0.5, 10.0, 3.0),   // inside the box
            light(-3.0, 900.0, 4.0), // 2 m from the box, but bright
        ];
        let mut out = Vec::new();
        select(
            &lights,
            Vec3::splat(-1.0),
            Vec3::splat(1.0),
            true,
            16,
            &mut out,
        );
        assert_eq!(out, [2, 3, 1]);
        select(
            &lights,
            Vec3::splat(-1.0),
            Vec3::splat(1.0),
            true,
            2,
            &mut out,
        );
        assert_eq!(out, [2, 3]);
    }

    #[test]
    fn actor_only_lights_skip_the_world() {
        let mut lights = [light(0.0, 10.0, 5.0)];
        lights[0].lights_world = false;
        let mut out = Vec::new();
        select(
            &lights,
            Vec3::splat(-1.0),
            Vec3::splat(1.0),
            true,
            16,
            &mut out,
        );
        assert!(out.is_empty());
        select(
            &lights,
            Vec3::splat(-1.0),
            Vec3::splat(1.0),
            false,
            16,
            &mut out,
        );
        assert_eq!(out, [0]);
    }

    #[test]
    fn scene_lights_get_a_range() {
        let mut source = scene::Light {
            name: None,
            color: Vec3::ONE,
            intensity: 4.0,
            range: Some(3.0),
            kind: scene::LightKind::Point,
            extras: None,
        };
        assert_eq!(PointLight::from_scene(&source, Vec3::X).range, 3.0);
        source.range = None;
        assert_eq!(PointLight::from_scene(&source, Vec3::X).range, 32.0);

        // Placed by its node; a node naming a missing light is skipped.
        let node = |light, at| scene::Node {
            name: None,
            transform: scene::Transform::from_translation(at),
            parent: None,
            children: Vec::new(),
            mesh: None,
            skin: None,
            light: Some(light),
            extras: None,
        };
        let scene = scene::Scene {
            nodes: vec![node(0, Vec3::Y * 2.0), node(5, Vec3::ZERO)],
            roots: vec![0, 1],
            lights: vec![source],
            ..scene::Scene::default()
        };
        let all = PointLight::all_in(&scene);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].position, Vec3::Y * 2.0);
    }
}
