//! Tests of `.map` reading and writing.

use super::*;

/// A face of an axis-aligned box.
fn face(points: [V3; 3], texture: &str) -> MapFace {
    MapFace {
        points,
        texture: texture.to_owned(),
        u: [1.0, 0.0, 0.0],
        v: [0.0, -1.0, 0.0],
        shift: [8.0, -4.5],
        rotate: 0.0,
        scale: [1.0, 0.5],
    }
}

/// A 64-unit cube from the origin.
fn cube() -> MapBrush {
    let s = 64.0;
    MapBrush {
        faces: vec![
            face([[0.0, 0.0, s], [0.0, s, s], [s, s, s]], "base/top"),
            face([[0.0, 0.0, 0.0], [s, 0.0, 0.0], [s, s, 0.0]], "base/floor"),
            face([[0.0, 0.0, 0.0], [0.0, 0.0, s], [s, 0.0, s]], "base/wall"),
            face([[0.0, s, 0.0], [s, s, 0.0], [s, s, s]], "base/wall"),
            face([[0.0, 0.0, 0.0], [0.0, s, 0.0], [0.0, s, s]], "base/wall"),
            face([[s, 0.0, 0.0], [s, 0.0, s], [s, s, s]], "base/wall"),
        ],
    }
}

fn sample() -> MapFile {
    MapFile {
        header: vec![" Game: Exodus3D".to_owned(), " Format: Valve".to_owned()],
        entities: vec![
            MapEntity {
                pairs: vec![
                    ("classname".to_owned(), "worldspawn".to_owned()),
                    ("message".to_owned(), "say \"hi\"".to_owned()),
                ],
                brushes: vec![cube(), cube()],
            },
            MapEntity {
                pairs: vec![
                    ("classname".to_owned(), "light".to_owned()),
                    ("origin".to_owned(), "32 32 48".to_owned()),
                ],
                brushes: Vec::new(),
            },
        ],
    }
}

#[test]
fn numbers() {
    assert_eq!(number(1.0), "1");
    assert_eq!(number(-0.000_000_1), "0");
    assert_eq!(number(671.999_878), "671.999878");
    assert_eq!(number(0.5), "0.5");
    assert_eq!(vector([1.0, -2.5, 0.0]), "1 -2.5 0");
}

#[test]
fn values_are_cleaned() {
    assert_eq!(clean_value("a\"b"), ("a\"b".to_owned(), false));
    assert_eq!(clean_value("x\ny\\\\"), ("x y".to_owned(), true));
}

#[test]
fn writes_numbered_entities_and_brushes() {
    let text = sample().write();
    let expected_start = "// Game: Exodus3D\n// Format: Valve\n// entity 0\n{\n\"classname\" \"worldspawn\"\n\"message\" \"say \\\"hi\\\"\"\n// brush 0\n{\n( 0 0 64 ) ( 0 64 64 ) ( 64 64 64 ) base/top [ 1 0 0 8 ] [ 0 -1 0 -4.5 ] 0 1 0.5\n";
    assert!(text.starts_with(expected_start), "{text}");
    assert!(text.contains("// brush 1\n"));
    assert!(
        text.ends_with("// entity 1\n{\n\"classname\" \"light\"\n\"origin\" \"32 32 48\"\n}\n")
    );
}

#[test]
fn reads_back_what_it_writes() {
    let map = sample();
    let text = map.write();
    let read = MapFile::read(&text).unwrap();
    assert_eq!(read, map);
    assert_eq!(read.write(), text);
    assert_eq!(read.entities[1].classname(), "light");
    assert_eq!(read.entities[1].get("origin"), Some("32 32 48"));
    assert_eq!(read.entities[1].get("missing"), None);
}

#[test]
fn reads_files_of_other_editors() {
    // No header, comments between items, Windows line ends, quoted
    // texture names and tabs.
    let text = "{\r\n\"classname\" \"worldspawn\" // the world\r\n{\r\n\t( 0 0 64 ) ( 0 64 64 ) ( 64 64 64 ) \"base/top\" [ 1 0 0 0 ] [ 0 -1 0 0 ] 0 1 1\r\n}\r\n}\r\n// trailing comment\r\n";
    let map = MapFile::read(text).unwrap();
    assert!(map.header.is_empty());
    assert_eq!(map.entities[0].brushes[0].faces[0].texture, "base/top");
    assert_eq!(map.entities[0].brushes[0].faces[0].points[2], [64.0; 3]);
}

#[test]
fn fingerprints_follow_the_face_lines() {
    let a = cube();
    let mut b = cube();
    assert_eq!(a.fingerprint(), b.fingerprint());
    b.faces[0].shift[0] = 9.0;
    assert_ne!(a.fingerprint(), b.fingerprint());
    // FNV-1a's published test value for the empty input.
    assert_eq!(fingerprint(""), 0xcbf2_9ce4_8422_2325);
}

fn error(text: &str) -> MapError {
    MapFile::read(text).unwrap_err()
}

#[test]
fn errors_name_the_line() {
    let e = error(
        "{\n\"classname\" \"worldspawn\"\n{\n( 0 0 0 ) ( 1 0 0 ) ( 0 1 0 ) tex 0 0 0 1 1\n}\n}\n",
    );
    assert_eq!(e.line, 4);
    assert!(e.message.contains("Valve 220"), "{e}");
    assert!(e.to_string().starts_with("line 4: "));

    let e = error("{\n\"key\"\n}");
    assert_eq!(e.line, 3);
    assert!(e.message.contains("no quoted value"), "{e}");

    let e = error("{\n\"key\" \"open\n\"\n}");
    assert_eq!(e.line, 2);
    assert!(e.message.contains("past the end of its line"), "{e}");

    assert!(
        error("{\n\"key\" \"never closed")
            .message
            .contains("no closing quote")
    );
    assert!(error("}").message.contains("to start an entity"));
    assert!(error("{\n\"a\" \"b\"\n").message.contains("the file ends"));
    assert!(error("{ ( 1 2 3 ) }").message.contains("expected a key"));
    assert!(error("{ { patchDef2 { } } }").message.contains("patchDef2"));
    assert!(error("{ { ( 1 2 x ) } }").message.contains("`x`"));
    assert!(error("{ { ( 1 2 inf ) } }").message.contains("`inf`"));
    assert!(
        error("{ { ( 1 2 3 ) ( 1 2 3 ) ( 1 2 3 ) ( x ) } }")
            .message
            .contains("texture name")
    );
    assert!(
        error("{ { ( 1 2 3 ) ( 1 2 3 ) ( 1 2 3 ) t [ 1 0 0 0 } }")
            .message
            .contains("`]`")
    );
    assert!(error("{ { ] } }").message.contains("a face or"));
    assert!(
        error("{ { ( 1 2 3 ) ( 1 2 3 ) ( 1 2 3 ) t [ 1 0 0 0 ] [ 0 1 0 0 ] 0 1 ( } }")
            .message
            .contains("a number")
    );
}

#[test]
fn refuses_huge_files() {
    let text = " ".repeat(MAX_MAP_BYTES + 1);
    assert!(error(&text).message.contains("larger than"));
}

#[test]
fn awkward_texture_names_are_quoted() {
    let mut map = sample();
    map.entities[0].brushes[0].faces[0].texture = "my wall (old)".to_owned();
    map.entities[0].brushes[0].faces[1].texture = String::new();
    map.entities[0].brushes[0].faces[2].texture = "//x".to_owned();
    let text = map.write();
    assert!(text.contains(" \"my wall (old)\" [ "));
    assert_eq!(MapFile::read(&text).unwrap(), map);
}
