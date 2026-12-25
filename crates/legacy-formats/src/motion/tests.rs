use super::*;

const MOTION: &str = "Genesis_Motion_File v1.0\r\nNumMotions 1\r\nModelNum 3\r\n\
MOTN 0.F0\nNameID \nMaintainNames 1\nPathCount 1\nNameChecksum 2679\nEvents 0\n\
NameArray 1\nSBLK 0.F0\nStrings 1\nFixedPath\nPathArray 1\nPATH 0.F2\n\
Rotation 1 4\nKeys 2 1 1 0\n0 1 0\n0 0\n2 3.1415927\n\
Translation 1 1\nKeys 3 1 2 1\n0 0.5\n1 2 3\n4 5 6\n7 8 9\n";

#[test]
fn reads_model_motions() {
    let motions = parse_model_motions(MOTION.as_bytes()).unwrap();
    assert_eq!(motions.len(), 1);
    let m = &motions[0];
    assert_eq!(m.model, 3);
    assert_eq!(m.motion.name, "");
    assert_eq!(m.motion.name_checksum, 2679);
    assert_eq!(m.motion.bone_names, Some(vec!["FixedPath".to_owned()]));
    let rotation = m.motion.paths[0].rotation.as_ref().unwrap();
    assert_eq!(rotation.interpolation, RotationInterpolation::Slerp);
    assert_eq!(rotation.times, vec![0.0, 2.0]);
    // A half turn about +Y.
    let [w, x, y, z] = rotation.values[1];
    assert!(w.abs() < 1e-6 && x == 0.0 && (y - 1.0).abs() < 1e-6 && z == 0.0);
    let translation = m.motion.paths[0].translation.as_ref().unwrap();
    assert!(translation.looped);
    assert_eq!(translation.times, vec![0.0, 0.5, 1.0]);
    assert_eq!(translation.values[2], [7.0, 8.0, 9.0]);
}

#[test]
fn damaged_motions_are_errors() {
    for cut in 0..MOTION.len() {
        let _ = parse_model_motions(&MOTION.as_bytes()[..cut]);
    }
    let wrong = MOTION.replace("PathArray 1", "PathArray 2");
    assert!(parse_model_motions(wrong.as_bytes()).is_err());
    let backwards = MOTION.replace("2 3.1415927", "-1 3.1415927");
    assert!(parse_model_motions(backwards.as_bytes()).is_err());
}

/// The motion alone, as in a `.mot` file.
fn single() -> String {
    MOTION.split_once("ModelNum 3\r\n").unwrap().1.to_owned()
}

fn error(text: &str) -> String {
    match parse_motion(text.as_bytes()) {
        Err(crate::ParseError::Invalid { reason, .. }) => reason,
        other => panic!("expected an error, got {other:?}"),
    }
}

#[test]
fn reads_a_motion_file_with_events() {
    let text = single().replace(
        "Events 0\n",
        "Events 1\nTKEV 0.F0\nDataSize 12\nTimeKeys 2\n0.5\nstep\n1.25 extra\nland here\n",
    );
    let motion = parse_motion(format!("NameID walk\n{text}").as_bytes());
    // NameID must come after the signature line.
    assert!(motion.is_err());
    let text = text.replace("NameID \n", "NameID walk\n");
    let motion = parse_motion(text.as_bytes()).unwrap();
    assert_eq!(motion.name, "walk");
    assert!(motion.maintain_names);
    assert_eq!(
        motion.events,
        vec![
            Event {
                time: 0.5,
                text: "step".to_owned()
            },
            Event {
                time: 1.25,
                text: "land here".to_owned()
            },
        ]
    );
}

#[test]
fn channels_may_be_absent_and_names_left_out() {
    let text = single()
        .replace(
            "NameArray 1\nSBLK 0.F0\nStrings 1\nFixedPath\n",
            "NameArray 0\n",
        )
        .replace(
            "Rotation 1 4\nKeys 2 1 1 0\n0 1 0\n0 0\n2 3.1415927\n",
            "Rotation 0 0\n",
        );
    let motion = parse_motion(text.as_bytes()).unwrap();
    assert_eq!(motion.bone_names, None);
    assert!(motion.paths[0].rotation.is_none());
    assert!(motion.paths[0].translation.is_some());
}

#[test]
fn interpolation_codes_are_read() {
    let rotation = |code: u32| {
        let text = single().replace("Keys 2 1 1 0", &format!("Keys 2 {code} 1 0"));
        parse_motion(text.as_bytes()).map(|m| m.paths[0].rotation.clone().unwrap().interpolation)
    };
    assert_eq!(rotation(0).unwrap(), RotationInterpolation::Linear);
    assert_eq!(rotation(2).unwrap(), RotationInterpolation::Squad);
    assert!(rotation(3).is_err());
    let translation = |code: u32| {
        let text = single().replace("Keys 3 1 2 1", &format!("Keys 3 {code} 2 1"));
        parse_motion(text.as_bytes()).map(|m| m.paths[0].translation.clone().unwrap().interpolation)
    };
    assert_eq!(translation(0).unwrap(), TranslationInterpolation::Linear);
    assert_eq!(
        translation(2).unwrap(),
        TranslationInterpolation::HermiteZeroTangents
    );
    assert!(translation(5).is_err());
}

#[test]
fn old_paths_have_no_interpolation_code() {
    // Version 0.F1: "Rotation 1" without a code (spec 5.10).
    let text = single()
        .replace("PATH 0.F2", "PATH 0.F1")
        .replace("Rotation 1 4", "Rotation 1")
        .replace("Translation 1 1", "Translation 1");
    assert!(parse_motion(text.as_bytes()).is_ok());
    assert!(error(&single().replace("Rotation 1 4", "Rotation 1")).contains("interpolation code"));
}

#[test]
fn each_mistake_has_its_own_reason() {
    let cases = [
        ("MOTN 0.F0", "MOTN 0.E0", "older than supported"),
        ("MOTN 0.F0", "MOTN zz", "unreadable"),
        ("MOTN 0.F0", "MOTX 0.F0", "expected MOTN"),
        ("PathCount 1", "PathCount 2", "PathCount says 2"),
        ("PathCount 1", "PathCount x", "not a valid number"),
        ("MaintainNames 1", "MaintainNames 2", "must be 0 or 1"),
        (
            "Strings 1\nFixedPath\n",
            "Strings 2\nA\nB\n",
            "2 bone names for 1 paths",
        ),
        ("Events 0", "Speed 0", "unknown motion keyword"),
        ("Keys 2 1 1 0", "Keys 2 1 1 3", "loop flag 3"),
        ("Keys 2 1 1 0", "Keys 2 1 1", "needs a count"),
        ("Keys 2 1 1 0", "Keys 99999 1 1 0", "cannot fit"),
        ("0 1 0\n", "0 1\n", "hinge axis needs 3 numbers"),
        ("0 0.5\n", "0\n", "key times needs 2 numbers"),
        ("4 5 6\n", "4 inf 6\n", "not a finite number"),
        ("Rotation 1 4", "Rotation", "without a flag"),
        ("Translation 1 1", "Scale 1 1", "expected Translation"),
    ];
    for (from, to, expected) in cases {
        let text = single().replace(from, to);
        assert_ne!(text, single(), "{from:?} not found");
        let got = error(&text);
        assert!(got.contains(expected), "{expected:?} not in {got:?}");
    }
    assert!(error("").contains("ends before MOTN"));
    let without_paths = single().split_once("PathArray").unwrap().0.to_owned();
    assert!(error(&without_paths).contains("ends before"));
    let header = MOTION.replace("Genesis_Motion_File", "Motion_File");
    assert!(parse_model_motions(header.as_bytes()).is_err());
    let model = MOTION.replace("ModelNum 3", "ModelNum -3");
    assert!(parse_model_motions(model.as_bytes()).is_err());
}

#[test]
fn text_stops_at_a_zero_byte() {
    let mut bytes = single().into_bytes();
    bytes.extend(b"\0garbage that is never read");
    assert!(parse_motion(&bytes).is_ok());
}
