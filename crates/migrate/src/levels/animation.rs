//! Model motions as glTF animations (spec 4.19, 5.10).

use std::collections::BTreeMap;

use gltf_json as json;
use legacy_formats::motion::ModelMotion;
use serde_json::json as value;

use super::LevelWriter;
use crate::animation::{IDENTITY, rotation_sampler, translation_sampler};
use crate::glb::{channel, raw};
use crate::math::add;

impl LevelWriter<'_> {
    /// Model motions as animations (spec 4.19, 5.10).
    pub(super) fn animations(
        &mut self,
        model_nodes: &BTreeMap<u32, json::Index<json::Node>>,
    ) -> Result<(), String> {
        let motions = match self.level.model_motions() {
            Ok(m) => m,
            Err(e) => {
                self.notes.warnings.push(format!(
                    "the model motions cannot be read, none were written: {e}"
                ));
                return Ok(());
            }
        };
        for ModelMotion { model, motion } in motions {
            let Some(&node) = model_nodes.get(&model) else {
                self.notes.warnings.push(format!(
                    "a motion for model {model}, which does not exist, was left out"
                ));
                continue;
            };
            let origin = self
                .level
                .models
                .get(model as usize)
                .map_or([0.0; 3], |m| m.origin);
            if motion.paths.len() > 1 {
                self.notes.warnings.push(format!(
                    "the motion of model {model} has {} paths; only the first moves a model",
                    motion.paths.len()
                ));
            }
            let Some(path) = motion.paths.first() else {
                continue;
            };
            let mut samplers = Vec::new();
            let mut channels = Vec::new();
            let mut looped = false;
            if let Some(keys) = &path.translation {
                looped |= keys.looped;
                let scale = self.scale;
                let sampler = translation_sampler(&mut self.glb, self.notes, keys, |v| {
                    add(origin, v).map(|c| c * scale)
                });
                channels.push(channel(
                    &mut samplers,
                    sampler,
                    node,
                    json::animation::Property::Translation,
                ));
            }
            if let Some(keys) = &path.rotation {
                looped |= keys.looped;
                let sampler = rotation_sampler(&mut self.glb, self.notes, keys, IDENTITY);
                channels.push(channel(
                    &mut samplers,
                    sampler,
                    node,
                    json::animation::Property::Rotation,
                ));
            }
            if channels.is_empty() {
                continue;
            }
            let name = self
                .glb
                .root
                .nodes
                .get(node.value())
                .and_then(|n| n.name.clone());
            let extras = value!({ "model": model, "looped": looped, "motion": motion.name });
            self.glb.root.push(json::Animation {
                extensions: None,
                extras: raw(&extras)?,
                channels,
                name,
                samplers,
            });
        }
        Ok(())
    }
}
