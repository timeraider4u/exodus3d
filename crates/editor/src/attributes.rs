//! What the Brush Attributes and Face Attributes dialogs edit
//! (`EDITOR_WORKFLOWS.md` 1.5, 1.8): the selection's values, and the
//! change that carries only what the designer altered, so that brushes
//! or faces that differ keep the values nobody touched.

use brush::extras::{FaceExtras, brush_flags, face_flags};
use edit::{Adjustment, BrushChange, Document, FaceChange, FaceRef, new_face_extras};

/// The brush types in the dialog's order, of which a brush has one
/// (1.5, spec 6.5).
pub(crate) const BRUSH_TYPES: [(&str, u32); 6] = [
    ("Solid", brush_flags::SOLID),
    ("Clip", brush_flags::CLIP),
    ("Empty", brush_flags::EMPTY),
    ("Window", brush_flags::WINDOW),
    ("Hint", brush_flags::HINT),
    ("Cut", brush_flags::SUBTRACT),
];

/// The brush options other than Hollow, which comes with its thickness
/// (1.5, spec 6.5).
pub(crate) const BRUSH_OPTIONS: [(&str, u32); 5] = [
    ("Wavy", brush_flags::WAVY),
    ("Detail", brush_flags::DETAIL),
    ("Area", brush_flags::AREA),
    ("Flocking", brush_flags::FLOCKING),
    ("Sheet", brush_flags::SHEET),
];

/// The face flags the dialog offers (1.8, spec 6.6a).
pub(crate) const FACE_OPTIONS: [(&str, u32); 8] = [
    ("Mirror", face_flags::MIRROR),
    ("Sky", face_flags::SKY),
    ("Texture Lock", face_flags::TEXTURE_LOCK),
    ("Full Bright", face_flags::FULL_BRIGHT),
    ("Gouraud", face_flags::GOURAUD),
    ("Flat", face_flags::FLAT),
    ("Light", face_flags::LIGHT),
    ("Transparent", face_flags::TRANSPARENT),
];

/// The flags of several brushes or faces as a dialog edits them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Flags {
    /// The first one's flags, with the designer's changes.
    value: u32,
    /// The bits that differ among them.
    mixed: u32,
    /// The bits the designer set or cleared.
    touched: u32,
}

impl Flags {
    /// The flags of `all`; none gives no flags.
    fn of(all: impl IntoIterator<Item = u32>) -> Self {
        let mut all = all.into_iter();
        let value = all.next().unwrap_or(0);
        let mixed = all.fold(0, |mixed, flags| mixed | (flags ^ value));
        Self {
            value,
            mixed,
            touched: 0,
        }
    }

    /// Whether `bits` differ among them and the designer left them alone.
    pub(crate) fn is_mixed(&self, bits: u32) -> bool {
        self.mixed & !self.touched & bits != 0
    }

    /// Whether every bit of `bits` is set.
    pub(crate) fn has(&self, bits: u32) -> bool {
        self.value & bits == bits
    }

    /// Sets or clears `bits` for all of them.
    pub(crate) fn set(&mut self, bits: u32, on: bool) {
        if on {
            self.value |= bits;
        } else {
            self.value &= !bits;
        }
        self.touched |= bits;
    }

    /// Gives all of them the brush type `kind`.
    pub(crate) fn set_type(&mut self, kind: u32) {
        self.value = (self.value & !brush_flags::TYPES) | kind;
        self.touched |= brush_flags::TYPES;
    }

    /// Their common brush type, if they share one.
    pub(crate) fn kind(&self) -> Option<u32> {
        (!self.is_mixed(brush_flags::TYPES)).then_some(self.value & brush_flags::TYPES)
    }

    /// The flags and mask a change sends, or `None` for no change.
    fn change(&self) -> (Option<u32>, Option<u32>) {
        if self.touched == 0 {
            (None, None)
        } else {
            (Some(self.value), Some(self.touched))
        }
    }
}

/// The Brush Attributes dialog's values.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BrushForm {
    /// The name: the brushes' common name, or empty when they differ.
    pub(crate) name: String,
    original_name: String,
    /// Their flags.
    pub(crate) flags: Flags,
    /// The wall thickness of a hollow brush: the first brush's.
    pub(crate) hull_size: f64,
    original_hull: f64,
    /// The names of the user content bits, from the definitions.
    pub(crate) contents: Vec<(String, u32)>,
    /// How many brushes the dialog changes.
    pub(crate) count: usize,
    /// Whether the name field still has to take the keyboard focus.
    pub(crate) focus: bool,
}

impl BrushForm {
    /// The selected brushes' values; `None` when no brush is selected.
    #[must_use]
    pub(crate) fn of(document: &Document) -> Option<Self> {
        let content = document.content();
        let brushes: Vec<_> = document
            .selection()
            .brushes
            .iter()
            .filter_map(|id| content.brush(*id))
            .collect();
        let first = brushes.first()?;
        let name = if brushes.iter().all(|b| b.name == first.name) {
            first.name.clone()
        } else {
            String::new()
        };
        let contents = document
            .definitions()
            .contents
            .iter()
            .map(|c| (c.name.clone(), c.bit))
            .collect();
        Some(Self {
            original_name: name.clone(),
            name,
            flags: Flags::of(brushes.iter().map(|b| b.flags)),
            hull_size: first.hull_size,
            original_hull: first.hull_size,
            contents,
            count: brushes.len(),
            focus: true,
        })
    }

    /// The change that carries what the designer altered, if anything.
    #[must_use]
    pub(crate) fn change(&self) -> Option<BrushChange> {
        let (flags, flags_mask) = self.flags.change();
        let change = BrushChange {
            name: (self.name != self.original_name).then(|| self.name.clone()),
            flags,
            flags_mask,
            hull_size: (self.hull_size.to_bits() != self.original_hull.to_bits())
                .then_some(self.hull_size),
        };
        (change != BrushChange::default()).then_some(change)
    }
}

/// The values of the Face Attributes dialog other than flags.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct FaceValues {
    /// Light a light face gives off.
    pub(crate) light: i32,
    /// Texture offset X and Y.
    pub(crate) shift: [f64; 2],
    /// Draw scale X and Y.
    pub(crate) scale: [f64; 2],
    /// Lightmap scale X and Y.
    pub(crate) light_scale: [f64; 2],
    /// Texture angle in degrees.
    pub(crate) rotate: f64,
    /// Mip-map bias.
    pub(crate) mipmap_bias: f64,
    /// Reflectivity scale.
    pub(crate) reflectivity: f64,
    /// Transparency value.
    pub(crate) translucency: f64,
}

impl FaceValues {
    fn of(map: &brush::map::MapFace, extras: &FaceExtras) -> Self {
        Self {
            light: extras.light,
            shift: map.shift,
            scale: map.scale,
            light_scale: extras.light_scale,
            rotate: map.rotate,
            mipmap_bias: extras.mipmap_bias,
            reflectivity: extras.reflectivity,
            translucency: extras.translucency,
        }
    }
}

/// The Face Attributes dialog's values: those of the first face, which
/// go to every face for each value the designer changes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FaceForm {
    /// The faces' flags.
    pub(crate) flags: Flags,
    /// The other values.
    pub(crate) values: FaceValues,
    original: FaceValues,
    defaults: FaceValues,
    /// Flip Horizontal: negates the X scale.
    pub(crate) flip_x: bool,
    /// Flip Vertical: negates the Y scale.
    pub(crate) flip_y: bool,
    /// How many faces the dialog changes.
    pub(crate) count: usize,
    /// Whether the offset field still has to take the keyboard focus.
    pub(crate) focus: bool,
}

/// The faces texturing works on: the selected faces, or in brush
/// adjustment every face of the selected brushes.
#[must_use]
pub(crate) fn texture_targets(document: &Document) -> Vec<FaceRef> {
    let selection = document.selection();
    match document.settings().adjustment {
        Adjustment::Faces => selection.faces.iter().copied().collect(),
        Adjustment::Brushes => selection
            .brushes
            .iter()
            .filter_map(|id| document.content().brush(*id))
            .flat_map(|b| (0..b.faces.len()).map(|face| FaceRef { brush: b.id, face }))
            .collect(),
    }
}

impl FaceForm {
    /// The target faces' values; `None` when there is no target face.
    #[must_use]
    pub(crate) fn of(document: &Document) -> Option<Self> {
        let info = &document.content().info;
        let fresh = new_face_extras(info.lightmap_scale);
        let faces: Vec<_> = texture_targets(document)
            .into_iter()
            .filter_map(|f| document.content().brush(f.brush)?.faces.get(f.face))
            .collect();
        let first = faces.first()?;
        let extras = |f: &edit::Face| f.extras.clone().unwrap_or_else(|| fresh.clone());
        let values = FaceValues::of(&first.map, &extras(first));
        let mut defaults = FaceValues::of(&first.map, &fresh);
        defaults.shift = [0.0; 2];
        defaults.scale = [info.draw_scale; 2];
        defaults.rotate = 0.0;
        Some(Self {
            flags: Flags::of(faces.iter().map(|f| extras(f).flags)),
            values,
            original: values,
            defaults,
            flip_x: false,
            flip_y: false,
            count: faces.len(),
            focus: true,
        })
    }

    /// Defaults: the values and dialog flags of a new face.
    pub(crate) fn set_defaults(&mut self) {
        self.values = self.defaults;
        for (_, bit) in FACE_OPTIONS {
            self.flags.set(bit, false);
        }
        self.flip_x = false;
        self.flip_y = false;
    }

    /// The change that carries what the designer altered, if anything.
    #[must_use]
    pub(crate) fn change(&self) -> Option<FaceChange> {
        let (flags, flags_mask) = self.flags.change();
        let (v, o) = (&self.values, &self.original);
        let changed = |new: f64, old: f64| new.to_bits() != old.to_bits();
        let pair = |new: [f64; 2], old: [f64; 2]| {
            (changed(new[0], old[0]) || changed(new[1], old[1])).then_some(new)
        };
        let one = |new: f64, old: f64| changed(new, old).then_some(new);
        let change = FaceChange {
            flags,
            flags_mask,
            light: (v.light != o.light).then_some(v.light),
            shift: pair(v.shift, o.shift),
            scale: pair(v.scale, o.scale),
            light_scale: pair(v.light_scale, o.light_scale),
            rotate: one(v.rotate, o.rotate),
            mipmap_bias: one(v.mipmap_bias, o.mipmap_bias),
            reflectivity: one(v.reflectivity, o.reflectivity),
            translucency: one(v.translucency, o.translucency),
            flip_x: self.flip_x,
            flip_y: self.flip_y,
        };
        (change != FaceChange::default()).then_some(change)
    }
}

#[cfg(test)]
#[path = "attributes_tests.rs"]
mod tests;
