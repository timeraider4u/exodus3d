//! From a [`Level`] to [`Content`] and back.

use std::sync::Arc;

use brush::Level;
use brush::extras::{
    BrushExtras, EntityExtras, Extras, FORMAT, VERSION, brush_flags, fingerprint_text,
};
use brush::map::keys::{GROUP_FLAGS_KEY, WORLD_CLASS};
use brush::map::{MapBrush, MapEntity, MapFile};

use super::{
    Brush, Content, DEFAULT_GROUP, Entity, EntityMeta, Face, Ids, LevelInfo, MIN_HULL_SIZE,
    NO_NAME, default_group,
};

/// A brush read from the `.map`, with its side-file entry when there is
/// one.
fn brush(id: super::BrushId, map: MapBrush, side: Option<BrushExtras>, flags: u32) -> Brush {
    let name = map
        .faces
        .first()
        .map_or_else(|| NO_NAME.to_owned(), |f| f.texture.clone());
    let face_extras = side.as_ref().map(|s| s.faces.clone()).unwrap_or_default();
    let faces = map
        .faces
        .into_iter()
        .enumerate()
        .map(|(i, map)| Face {
            map,
            extras: face_extras.get(i).cloned().flatten(),
        })
        .collect();
    match side {
        Some(side) => Brush {
            id,
            faces,
            name: side.name,
            flags: side.flags,
            group: side.group,
            hull_size: side.hull_size,
            source: Some(side.source),
        },
        None => Brush {
            id,
            faces,
            name,
            flags,
            group: DEFAULT_GROUP,
            hull_size: MIN_HULL_SIZE,
            source: None,
        },
    }
}

impl Content {
    /// The content of a level read from its files.
    pub(crate) fn from_level(level: Level, ids: &mut Ids) -> Self {
        let Level { map, extras } = level;
        let (mut side_brushes, side_entities, info, models, groups) = match extras {
            Some(e) => (
                e.brushes.into_iter(),
                e.entities,
                LevelInfo {
                    axes: e.axes,
                    source: e.source,
                    sky_used: e.sky_used,
                    compile: e.compile,
                    draw_scale: e.draw_scale,
                    lightmap_scale: e.lightmap_scale,
                },
                e.models,
                e.groups,
            ),
            None => (
                Vec::new().into_iter(),
                Vec::new(),
                LevelInfo::default(),
                Vec::new(),
                Vec::new(),
            ),
        };
        let mut entities = Vec::with_capacity(map.entities.len());
        for (index, entity) in map.entities.into_iter().enumerate() {
            let group_flags = entity
                .get(GROUP_FLAGS_KEY)
                .and_then(|v| v.trim().parse::<u32>().ok())
                .unwrap_or(brush_flags::SOLID);
            let brushes = entity
                .brushes
                .into_iter()
                .map(|b| Arc::new(brush(ids.brush(), b, side_brushes.next(), group_flags)))
                .collect();
            let meta = side_entities
                .iter()
                .find(|e| e.entity == index)
                .map(|e| EntityMeta {
                    style: e.style,
                    editor_flags: e.editor_flags,
                    group: e.group,
                });
            entities.push(Arc::new(Entity {
                id: ids.entity(),
                pairs: entity.pairs,
                brushes,
                meta,
            }));
        }
        if entities
            .first()
            .is_none_or(|e| e.classname() != WORLD_CLASS)
        {
            let world = Content::new(ids).entities.remove(0);
            entities.insert(0, world);
        }
        let mut groups = groups;
        if !groups.iter().any(|g| g.id == DEFAULT_GROUP) {
            groups.insert(0, default_group());
        }
        Self {
            header: map.header,
            entities,
            models: models.into_iter().map(Arc::new).collect(),
            groups,
            info: Arc::new(info),
        }
    }

    /// The level's files: the `.map` and, always, a side file.
    pub fn to_level(&self) -> Level {
        let mut map = MapFile {
            header: self.header.clone(),
            entities: Vec::with_capacity(self.entities.len()),
        };
        let mut brushes = Vec::new();
        let mut entities = Vec::new();
        for (index, entity) in self.entities.iter().enumerate() {
            let mut out = MapEntity {
                pairs: entity.pairs.clone(),
                brushes: Vec::with_capacity(entity.brushes.len()),
            };
            for b in &entity.brushes {
                let map_brush = b.map_brush();
                let source = b.source.unwrap_or(brushes.len());
                brushes.push(BrushExtras {
                    entity: index,
                    source,
                    name: b.name.clone(),
                    flags: b.flags,
                    flag_words: brush_flags::words(b.flags),
                    group: b.group,
                    hull_size: b.hull_size,
                    fingerprint: fingerprint_text(map_brush.fingerprint()),
                    faces: b.faces.iter().map(|f| f.extras.clone()).collect(),
                });
                out.brushes.push(map_brush);
            }
            if let Some(meta) = entity.meta {
                entities.push(EntityExtras {
                    entity: index,
                    style: meta.style,
                    editor_flags: meta.editor_flags,
                    group: meta.group,
                });
            }
            map.entities.push(out);
        }
        let info = &*self.info;
        let extras = Extras {
            format: FORMAT.to_owned(),
            version: VERSION,
            axes: info.axes.clone(),
            source: info.source.clone(),
            brushes,
            entities,
            models: self.models.iter().map(|m| (**m).clone()).collect(),
            groups: self.groups.clone(),
            sky_used: info.sky_used.clone(),
            compile: info.compile.clone(),
            draw_scale: info.draw_scale,
            lightmap_scale: info.lightmap_scale,
        };
        Level {
            map,
            extras: Some(extras),
        }
    }
}
