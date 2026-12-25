use super::read::field_type;
use super::*;

#[test]
fn parsers() {
    assert_eq!(parse_int("12"), Some(12));
    assert_eq!(parse_int("-3.7"), Some(-3));
    assert_eq!(parse_int("x"), None);
    assert_eq!(parse_vec3("1 2.5 -3"), Some(Vec3::new(1.0, 2.5, -3.0)));
    assert_eq!(parse_vec3("1 2"), None);
    assert_eq!(parse_vec3("1 2 3 4"), None);
    assert_eq!(
        field_type("PathPoint"),
        FieldType::Entity("PathPoint".into())
    );
}
