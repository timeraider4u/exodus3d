//! Texturing (`EDITOR_WORKFLOWS.md` 1.8): applying textures, face
//! attributes, resetting faces, and picking a texture up.

use brush::extras::{FaceExtras, MAX_TRANSLUCENCY, face_flags};
use brush::geometry::{V3, cross, dot};
use brush::texture::map_axes_for_map_normal;
use serde::{Deserialize, Serialize};

use crate::content::{Face, new_face_extras};
use crate::document::{Document, EditError};
use crate::selection::FaceRef;
use crate::settings::Adjustment;
use crate::transform::normal;

/// The smallest texture scale kept: TrenchBroom treats 0 as 1.
const MIN_SCALE: f64 = 1e-6;

/// A change to the selected faces (1.8); `None` keeps a value.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FaceChange {
    /// Face flags (spec 6.6a).
    #[serde(default)]
    pub flags: Option<u32>,
    /// The bits of `flags` that change; the others keep each face's own
    /// value. `None` changes every bit.
    #[serde(default)]
    pub flags_mask: Option<u32>,
    /// The light a light face gives off.
    #[serde(default)]
    pub light: Option<i32>,
    /// Texture offsets X and Y, in texture pixels.
    #[serde(default)]
    pub shift: Option<[f64; 2]>,
    /// Draw scale X and Y.
    #[serde(default)]
    pub scale: Option<[f64; 2]>,
    /// Lightmap scale X and Y.
    #[serde(default)]
    pub light_scale: Option<[f64; 2]>,
    /// Texture angle in degrees.
    #[serde(default)]
    pub rotate: Option<f64>,
    /// Mip-map bias.
    #[serde(default)]
    pub mipmap_bias: Option<f64>,
    /// Reflectivity scale.
    #[serde(default)]
    pub reflectivity: Option<f64>,
    /// Transparency value, 0–255.
    #[serde(default)]
    pub translucency: Option<f64>,
    /// Flip Horizontal: negates the X scale.
    #[serde(default)]
    pub flip_x: bool,
    /// Flip Vertical: negates the Y scale.
    #[serde(default)]
    pub flip_y: bool,
}

impl FaceChange {
    fn check(&self) -> Result<(), EditError> {
        let numbers = [
            self.rotate,
            self.mipmap_bias,
            self.reflectivity,
            self.translucency,
        ];
        let pairs = [self.shift, self.scale, self.light_scale];
        let finite = numbers.iter().flatten().all(|x| x.is_finite())
            && pairs.iter().flatten().flatten().all(|x| x.is_finite());
        if !finite {
            return Err(EditError::Invalid("face values must be numbers".to_owned()));
        }
        if self
            .scale
            .is_some_and(|s| s.iter().any(|x| x.abs() < MIN_SCALE))
        {
            return Err(EditError::Invalid("a texture scale cannot be 0".to_owned()));
        }
        if self
            .translucency
            .is_some_and(|t| !(0.0..=MAX_TRANSLUCENCY).contains(&t))
        {
            return Err(EditError::Invalid(format!(
                "translucency lies in 0-{MAX_TRANSLUCENCY}"
            )));
        }
        Ok(())
    }

    fn touches_extras(&self) -> bool {
        self.flags.is_some()
            || self.light.is_some()
            || self.light_scale.is_some()
            || self.mipmap_bias.is_some()
            || self.reflectivity.is_some()
            || self.translucency.is_some()
    }
}

/// Turns `p` by `degrees` about the unit vector `axis`.
fn turn_about(p: V3, axis: V3, degrees: f64) -> V3 {
    let (s, c) = degrees.to_radians().sin_cos();
    let k = dot(axis, p) * (1.0 - c);
    let x = cross(axis, p);
    std::array::from_fn(|i| p[i] * c + x[i] * s + axis[i] * k)
}

fn is_locked(extras: Option<&FaceExtras>) -> bool {
    extras.is_some_and(|e| e.flags & face_flags::TEXTURE_LOCK != 0)
}

/// Applies a texture angle: an unlocked face takes the old projection at
/// the new angle (spec 6.6a); a locked face turns its axes about its
/// normal by the difference, as the projection turns them by −angle.
fn set_rotation(face: &mut Face, rotate: f64) {
    let Some(n) = normal(face) else {
        return;
    };
    if is_locked(face.extras.as_ref()) {
        let delta = -(rotate - face.map.rotate);
        face.map.u = turn_about(face.map.u, n, delta);
        face.map.v = turn_about(face.map.v, n, delta);
    } else {
        (face.map.u, face.map.v) = map_axes_for_map_normal(n, rotate);
    }
    face.map.rotate = rotate;
}

fn change_face(face: &mut Face, change: &FaceChange, lightmap_scale: f64) {
    if let Some(r) = change.rotate {
        set_rotation(face, r);
    }
    if let Some(s) = change.shift {
        face.map.shift = s;
    }
    if let Some(s) = change.scale {
        face.map.scale = s;
    }
    if change.flip_x {
        face.map.scale[0] = -face.map.scale[0];
    }
    if change.flip_y {
        face.map.scale[1] = -face.map.scale[1];
    }
    face.map.round_to_file();
    if !change.touches_extras() {
        return;
    }
    let e = face
        .extras
        .get_or_insert_with(|| new_face_extras(lightmap_scale));
    if let Some(f) = change.flags {
        let mask = change.flags_mask.unwrap_or(u32::MAX);
        e.flags = (e.flags & !mask) | (f & mask);
    }
    if let Some(l) = change.light {
        e.light = l;
    }
    if let Some(s) = change.light_scale {
        e.light_scale = s;
    }
    if let Some(m) = change.mipmap_bias {
        e.mipmap_bias = m;
    }
    if let Some(r) = change.reflectivity {
        e.reflectivity = r;
    }
    if let Some(t) = change.translucency {
        e.translucency = t;
    }
}

impl Document {
    /// The faces texturing works on: the selected faces, or in brush
    /// adjustment every face of the selected brushes. Each brush must be
    /// changeable.
    fn texture_targets(&self) -> Result<Vec<FaceRef>, EditError> {
        let faces: Vec<FaceRef> = match self.settings.adjustment {
            Adjustment::Faces => self.selection.faces.iter().copied().collect(),
            Adjustment::Brushes => self
                .selection
                .brushes
                .iter()
                .filter_map(|b| self.content.brush(*b))
                .flat_map(|b| (0..b.faces.len()).map(|face| FaceRef { brush: b.id, face }))
                .collect(),
        };
        if faces.is_empty() {
            return Err(EditError::NothingSelected);
        }
        for f in &faces {
            if let Some(brush) = self.content.brush(f.brush) {
                self.brush_changeable(brush)?;
            }
        }
        Ok(faces)
    }

    fn each_face(&mut self, faces: &[FaceRef], mut change: impl FnMut(&mut Face)) {
        let content = self.content_mut();
        for f in faces {
            if let Some(face) = content
                .brush_mut(f.brush)
                .and_then(|b| b.faces.get_mut(f.face))
            {
                change(face);
            }
        }
    }

    pub(crate) fn set_face_attributes(&mut self, change: &FaceChange) -> Result<(), EditError> {
        change.check()?;
        let faces = self.texture_targets()?;
        let lightmap_scale = self.content.info.lightmap_scale;
        self.each_face(&faces, |face| change_face(face, change, lightmap_scale));
        Ok(())
    }

    /// Gives the target faces texture `name`, which becomes the current
    /// texture.
    pub(crate) fn apply_texture(&mut self, name: &str) -> Result<(), EditError> {
        self.set_texture(name.to_owned())?;
        let faces = self.texture_targets()?;
        self.each_face(&faces, |face| face.map.texture = name.to_owned());
        Ok(())
    }

    /// Restores the default mapping of the target faces: no shift, no
    /// angle, the level's draw scale, the old projection (1.5, 1.8).
    pub(crate) fn reset_faces(&mut self) -> Result<(), EditError> {
        let faces = self.texture_targets()?;
        let scale = self.content.info.draw_scale;
        self.each_face(&faces, |face| {
            face.map.shift = [0.0; 2];
            face.map.scale = [scale; 2];
            face.map.rotate = 0.0;
            if let Some(n) = normal(face) {
                (face.map.u, face.map.v) = map_axes_for_map_normal(n, 0.0);
            }
            face.map.round_to_file();
        });
        Ok(())
    }

    /// Takes a face's texture as the current texture (the eyedropper,
    /// 1.4).
    pub(crate) fn pick_texture(&mut self, face: FaceRef) -> Result<(), EditError> {
        let name = self
            .content
            .brush(face.brush)
            .and_then(|b| b.faces.get(face.face))
            .map(|f| f.map.texture.clone())
            .ok_or_else(|| {
                EditError::NotFound(format!("face {} of brush {}", face.face, face.brush.0))
            })?;
        self.set_texture(name)
    }
}
