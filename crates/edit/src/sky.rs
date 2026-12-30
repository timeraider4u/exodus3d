//! The sky (`EDITOR_WORKFLOWS.md` 1.9, spec 6.10): a texture for each of
//! six sides with an on/off switch, a rotation axis and speed, and a
//! texture scale. It lives in the world entity's keys, as `migrate maps`
//! writes it, and the side file's `sky_used`.

use std::sync::Arc;

use brush::geometry::V3;
use brush::map::keys::{SKY_AXIS_KEY, SKY_DRAW_SCALE_KEY, SKY_ROTATION_KEY, SKY_SIDE_KEYS};
use brush::map::{number, vector};
use serde::{Deserialize, Serialize};

use crate::document::{Document, EditError};
use crate::entities::parse_point;

/// The sky's sides in spec 6.10's order: left, right, top, bottom, front,
/// back.
pub const SIDES: [&str; 6] = SKY_SIDE_KEYS;
/// The rotation axis when the level names none: up.
const DEFAULT_AXIS: V3 = [0.0, 0.0, 1.0];

/// One side of the sky.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkySide {
    /// Whether the side shows its texture.
    pub used: bool,
    /// The texture's name.
    pub texture: String,
}

/// The sky.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sky {
    /// The six sides, in the order of [`SIDES`].
    pub sides: [SkySide; 6],
    /// The rotation axis.
    pub axis: V3,
    /// The rotation speed in degrees per minute (spec 6.10).
    pub speed: f64,
    /// The texture scale.
    pub scale: f64,
}

impl Document {
    /// The level's sky.
    pub fn sky(&self) -> Sky {
        let world = &self.content.entities[0];
        let used = &self.content.info.sky_used;
        let number_of = |key: &str, default: f64| {
            world
                .get(key)
                .and_then(|v| v.trim().parse().ok())
                .unwrap_or(default)
        };
        Sky {
            sides: std::array::from_fn(|i| {
                let texture = world.get(SIDES[i]).unwrap_or_default().to_owned();
                SkySide {
                    used: used.get(i).copied().unwrap_or(!texture.is_empty()),
                    texture,
                }
            }),
            axis: world
                .get(SKY_AXIS_KEY)
                .and_then(parse_point)
                .unwrap_or(DEFAULT_AXIS),
            speed: number_of(SKY_ROTATION_KEY, 0.0),
            scale: number_of(SKY_DRAW_SCALE_KEY, 1.0),
        }
    }

    /// Sets the sky. A side that is off keeps no texture name in the
    /// level, as in converted levels.
    pub(crate) fn set_sky(&mut self, sky: &Sky) -> Result<(), EditError> {
        let finite = sky
            .axis
            .iter()
            .chain([&sky.speed, &sky.scale])
            .all(|x| x.is_finite());
        if !finite || sky.scale <= 0.0 || sky.axis.iter().all(|x| x.abs() < f64::EPSILON) {
            return Err(EditError::Invalid(
                "the sky needs an axis, a speed and a scale above 0".to_owned(),
            ));
        }
        let content = self.content_mut();
        let world = content.world_mut();
        world.set(SKY_AXIS_KEY, vector(sky.axis));
        world.set(SKY_ROTATION_KEY, number(sky.speed));
        world.set(SKY_DRAW_SCALE_KEY, number(sky.scale));
        for (key, side) in SIDES.iter().zip(&sky.sides) {
            let name = if side.used {
                side.texture.clone()
            } else {
                String::new()
            };
            world.set(key, name);
        }
        Arc::make_mut(&mut content.info).sky_used = sky.sides.iter().map(|s| s.used).collect();
        Ok(())
    }
}
