use super::*;

#[test]
fn translation_at_each_interpolation() {
    let mut keys = KeyList {
        interpolation: TranslationInterpolation::Linear,
        looped: false,
        times: vec![0.0, 2.0, 4.0],
        values: vec![[0.0; 3], [0.0, 10.0, 0.0], [0.0, 10.0, 20.0]],
    };
    assert_eq!(translation_at(&keys, 1.0), [0.0, 5.0, 0.0]);
    // Before the first and after the last key the ends hold.
    assert_eq!(translation_at(&keys, -5.0), [0.0; 3]);
    assert_eq!(translation_at(&keys, 9.0), [0.0, 10.0, 20.0]);
    keys.interpolation = TranslationInterpolation::HermiteZeroTangents;
    assert_eq!(translation_at(&keys, 1.0), [0.0, 5.0, 0.0]);
    assert_eq!(
        translation_at(&keys, 0.5)[1],
        10.0 * (3.0 * 0.0625 - 2.0 * 0.015_625)
    );
    keys.interpolation = TranslationInterpolation::Hermite;
    // Keys are hit exactly; between them the curve follows the
    // central-difference tangents, overshooting the straight line.
    assert_eq!(translation_at(&keys, 2.0), [0.0, 10.0, 0.0]);
    assert!(translation_at(&keys, 3.0)[1] > 10.0);
    keys.values.truncate(1);
    keys.times.truncate(1);
    assert_eq!(translation_at(&keys, 3.0), [0.0; 3]);
}

#[test]
fn squad_through_equal_keys_stays_put() {
    let q = [0.0, 0.0, 0.0, 1.0];
    let (t, v) = resample_squad(&[0.0, 1.0], &[q, q]);
    assert_eq!(t.len(), 31);
    assert!(v.iter().all(|r| (r[3] - 1.0).abs() < 1e-6));
}

#[test]
fn keys_at_the_same_time_are_dropped() {
    let mut notes = DecodeNotes::default();
    let (t, v) = increasing(&[0.0, 1.0, 1.0, 0.5, 2.0], &[0, 1, 2, 3, 4], &mut notes);
    assert_eq!(t, vec![0.0, 1.0, 2.0]);
    assert_eq!(v, vec![0, 1, 4]);
    assert!(notes.warnings[0].starts_with("2 motion keys"));
    assert_eq!(resample_squad(&[], &[]), (Vec::new(), Vec::new()));
}
