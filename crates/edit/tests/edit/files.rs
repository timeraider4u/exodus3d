//! Levels from files, groups, the sky, and deleting.

use brush::Level;
use brush::extras::brush_flags;
use edit::{Command, Document, GroupChange, Sky, SkySide};

use crate::common::{add_box, add_entity, ok, refused, select};

const MAP: &str = r#"// Game: Exodus3D
{
"classname" "func_group"
"brush_flags" "2"
{
( 0 0 0 ) ( 0 1 0 ) ( 0 0 1 ) w [ 0 1 0 0 ] [ 0 0 -1 0 ] 0 1 1
( 16 0 0 ) ( 16 0 1 ) ( 16 1 0 ) w [ 0 1 0 0 ] [ 0 0 -1 0 ] 0 1 1
( 0 0 0 ) ( 0 0 1 ) ( 1 0 0 ) w [ 1 0 0 0 ] [ 0 0 -1 0 ] 0 1 1
( 0 16 0 ) ( 1 16 0 ) ( 0 16 1 ) w [ 1 0 0 0 ] [ 0 0 -1 0 ] 0 1 1
( 0 0 0 ) ( 1 0 0 ) ( 0 1 0 ) w [ 1 0 0 0 ] [ 0 -1 0 0 ] 0 1 1
( 0 0 16 ) ( 0 1 16 ) ( 1 0 16 ) w [ 1 0 0 0 ] [ 0 -1 0 0 ] 0 1 1
}
}
"#;

#[test]
fn a_map_without_a_side_file_opens_with_a_world_and_group_flags() {
    let level = Level::read(MAP, None).unwrap();
    let doc = Document::open(level);
    let content = doc.content();
    assert_eq!(content.entities[0].classname(), "worldspawn");
    assert_eq!(content.entities.len(), 2);
    let (_, brush) = content.brushes().next().unwrap();
    assert_eq!(brush.flags, brush_flags::WINDOW);
    assert_eq!(brush.name, "w");
    assert_eq!(content.groups[0].name, "Default");
    let (map, extras) = doc.level().write();
    let again = Level::read(&map, extras.as_deref()).unwrap();
    assert_eq!(Document::open(again).level(), doc.level());
}

#[test]
fn groups_are_made_edited_and_deleted() {
    let mut doc = Document::new();
    ok(
        &mut doc,
        Command::CreateGroup {
            name: "outside".to_owned(),
        },
    );
    assert_eq!(doc.settings().current_group, 1);
    let a = add_box(&mut doc, [0.0; 3], [16.0; 3]);
    let light = add_entity(&mut doc, "light", [0.0; 3]);
    assert_eq!(doc.content().brush(a).unwrap().group, 1);
    refused(
        &mut doc,
        Command::CreateGroup {
            name: "outside".to_owned(),
        },
    );
    let rename = GroupChange {
        name: Some("yard".to_owned()),
        color: Some([0.0, 128.0, 0.0]),
        ..GroupChange::default()
    };
    ok(
        &mut doc,
        Command::EditGroup {
            id: 1,
            change: rename,
        },
    );
    refused(
        &mut doc,
        Command::EditGroup {
            id: 1,
            change: GroupChange {
                color: Some([0.0, 0.0, 300.0]),
                ..GroupChange::default()
            },
        },
    );
    ok(&mut doc, Command::DeselectAll);
    ok(
        &mut doc,
        Command::SelectGroup {
            id: 1,
            select: true,
        },
    );
    assert_eq!(
        (
            doc.selection().brushes.len(),
            doc.selection().entities.len()
        ),
        (1, 1)
    );
    ok(
        &mut doc,
        Command::SelectGroup {
            id: 1,
            select: false,
        },
    );
    assert!(doc.selection().is_empty());
    select(&mut doc, &[a]);
    ok(&mut doc, Command::AddToGroup { id: 0 });
    assert_eq!(doc.content().brush(a).unwrap().group, 0);
    ok(&mut doc, Command::DeleteGroup { id: 1 });
    assert_eq!(doc.content().entity(light).unwrap().group(), 0);
    assert_eq!(doc.settings().current_group, 0);
    refused(&mut doc, Command::DeleteGroup { id: 0 });
    refused(&mut doc, Command::SetCurrentGroup { id: 7 });
}

#[test]
fn the_sky_is_kept_in_the_world_keys() {
    let mut doc = Document::new();
    assert!(doc.sky().sides.iter().all(|s| !s.used));
    let side = |used: bool| SkySide {
        used,
        texture: "sky/a".to_owned(),
    };
    let sky = Sky {
        sides: [
            side(true),
            side(false),
            side(true),
            side(true),
            side(true),
            side(true),
        ],
        axis: [0.0, 1.0, 0.0],
        speed: 2.5,
        scale: 2.0,
    };
    ok(&mut doc, Command::SetSky(sky.clone()));
    let mut expected = sky.clone();
    expected.sides[1].texture.clear();
    assert_eq!(doc.sky(), expected);
    let world = &doc.content().entities[0];
    assert_eq!(world.get("SkyRight"), Some(""));
    assert_eq!(world.get("SkyRotation"), Some("2.5"));
    refused(&mut doc, Command::SetSky(Sky { scale: 0.0, ..sky }));
}

#[test]
fn delete_removes_brush_groups_it_empties_but_not_entities() {
    let level = Level::read(MAP, None).unwrap();
    let mut doc = Document::open(level);
    add_entity(&mut doc, "light", [8.0; 3]);
    ok(&mut doc, Command::SelectAll);
    let brushes: Vec<_> = doc.selection().brushes.iter().copied().collect();
    select(&mut doc, &brushes);
    ok(&mut doc, Command::Delete);
    let classes: Vec<&str> = doc
        .content()
        .entities
        .iter()
        .map(|e| e.classname())
        .collect();
    assert_eq!(classes, ["worldspawn", "light"]);
}

#[test]
fn brush_attributes_are_checked() {
    let mut doc = Document::new();
    add_box(&mut doc, [0.0; 3], [16.0; 3]);
    let change = |flags| {
        Command::SetBrushAttributes(edit::BrushChange {
            name: Some("glass".to_owned()),
            flags: Some(flags),
            flags_mask: None,
            hull_size: Some(0.5),
        })
    };
    refused(&mut doc, change(brush_flags::SOLID | brush_flags::WINDOW));
    refused(&mut doc, change(brush_flags::DETAIL));
    ok(&mut doc, change(brush_flags::WINDOW | brush_flags::DETAIL));
    let (_, b) = doc.content().brushes().next().unwrap();
    assert_eq!((b.name.as_str(), b.flags, b.hull_size), ("glass", 0xa, 1.0));
    let (_, extras) = doc.level().write();
    assert!(
        extras
            .unwrap()
            .contains("\"flag_words\": \"window detail\"")
    );
    // A hidden brush leaves the selection.
    ok(&mut doc, change(brush_flags::SOLID | brush_flags::HIDDEN));
    assert!(doc.selection().is_empty());
}
