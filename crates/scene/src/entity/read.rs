//! Reading entity data out of glTF `extras` and field text.

use std::collections::BTreeMap;

use glam::Vec3;
use serde_json::Value as Json;

use super::{FieldDef, FieldType};

pub(super) fn find<'a>(pairs: &'a [(String, String)], key: &str) -> Option<&'a str> {
    pairs
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .map(|(_, v)| v.as_str())
}

pub(super) fn parse_int(text: &str) -> Option<i64> {
    text.parse().ok().or_else(|| {
        let f: f64 = text.parse().ok()?;
        f.is_finite().then_some(f.trunc() as i64)
    })
}

pub(super) fn parse_vec3(text: &str) -> Option<Vec3> {
    let mut numbers = text.split_whitespace().map(str::parse::<f32>);
    let v = Vec3::new(
        numbers.next()?.ok()?,
        numbers.next()?.ok()?,
        numbers.next()?.ok()?,
    );
    numbers.next().is_none().then_some(v)
}

pub(super) fn read_pairs(pairs: &Json) -> Vec<(String, String)> {
    let Some(pairs) = pairs.as_array() else {
        return Vec::new();
    };
    pairs
        .iter()
        .filter_map(|pair| {
            let [k, v] = pair.as_array()?.as_slice() else {
                return None;
            };
            Some((k.as_str()?.to_owned(), v.as_str()?.to_owned()))
        })
        .collect()
}

pub(super) fn read_classes(classes: &Json) -> BTreeMap<String, Vec<FieldDef>> {
    let Some(classes) = classes.as_object() else {
        return BTreeMap::new();
    };
    classes
        .iter()
        .map(|(class, fields)| {
            let fields = fields.as_array().map_or(&[][..], Vec::as_slice);
            let defs = fields
                .iter()
                .filter_map(|f| {
                    let text = |key| f.get(key).and_then(Json::as_str);
                    Some(FieldDef {
                        name: text("name")?.to_owned(),
                        kind: field_type(text("type")?),
                        default: text("default").unwrap_or_default().to_owned(),
                    })
                })
                .collect();
            (class.clone(), defs)
        })
        .collect()
}

pub(super) fn field_type(name: &str) -> FieldType {
    match name {
        "int" => FieldType::Int,
        "float" => FieldType::Float,
        "point" => FieldType::Point,
        "color" => FieldType::Color,
        "string" => FieldType::String,
        "model" => FieldType::Model,
        "ptr" => FieldType::Pointer,
        class => FieldType::Entity(class.to_owned()),
    }
}
