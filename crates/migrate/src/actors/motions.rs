//! Motions as glTF animations of the bone nodes (spec 5.5, 5.7, 5.8, 5.10).

use gltf_json as json;
use legacy_formats::motion::{Motion, name_checksum};
use serde_json::json as value;

use super::ActorWriter;
use super::skeleton::Skeleton;
use crate::animation::{rotation_sampler, translation_sampler};
use crate::glb::{channel, raw};

impl ActorWriter<'_> {
    /// One animation per motion. A bone's node holds A · L(t): its
    /// attachment A after the motion's transform L(t) (spec 5.8), so each
    /// rotation key becomes rot(A) · key and each translation key A(key).
    pub(super) fn animations(&mut self, skeleton: &Skeleton) -> Result<(), String> {
        let names: Vec<String> = self.body.bones.iter().map(|b| b.name.clone()).collect();
        let checksum = name_checksum(&names);
        for (number, motion) in self.motions.iter().enumerate() {
            let title = if motion.name.is_empty() {
                format!("motion {number}")
            } else {
                motion.name.clone()
            };
            let Some(targets) = self.targets(motion, &names, checksum, &title) else {
                continue;
            };
            let mut samplers = Vec::new();
            let mut channels = Vec::new();
            let mut looped = false;
            for (path, bone) in motion.paths.iter().zip(targets) {
                let Some(bone) = bone else { continue };
                let (Some(&node), Some(&local)) =
                    (skeleton.nodes.get(bone), skeleton.local.get(bone))
                else {
                    continue;
                };
                if let Some(keys) = &path.translation {
                    looped |= keys.looped;
                    let scale = self.scale;
                    let sampler = translation_sampler(&mut self.glb, self.notes, keys, |v| {
                        local.apply(v.map(|c| c * scale))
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
                    let sampler =
                        rotation_sampler(&mut self.glb, self.notes, keys, local.quaternion());
                    channels.push(channel(
                        &mut samplers,
                        sampler,
                        node,
                        json::animation::Property::Rotation,
                    ));
                }
            }
            if channels.is_empty() {
                self.notes
                    .warnings
                    .push(format!("motion {title:?} moves no bone and was left out"));
                continue;
            }
            let events: Vec<_> = motion
                .events
                .iter()
                .map(|e| value!({ "time": e.time, "text": e.text }))
                .collect();
            let extras = value!({ "motion": number, "looped": looped, "events": events });
            self.glb.root.push(json::Animation {
                extensions: None,
                extras: raw(&extras)?,
                channels,
                name: Some(title),
                samplers,
            });
        }
        Ok(())
    }

    /// The bone each path drives (spec 5.7): the bone with the name the
    /// motion gives the path, or, for a motion without names whose checksum
    /// equals the body's, the bone in the same place. `None` when the
    /// motion cannot be matched to this body at all.
    fn targets(
        &mut self,
        motion: &Motion,
        names: &[String],
        checksum: i32,
        title: &str,
    ) -> Option<Vec<Option<usize>>> {
        let targets: Vec<Option<usize>> = match &motion.bone_names {
            Some(paths) => paths
                .iter()
                .map(|p| names.iter().position(|n| n == p))
                .collect(),
            None if motion.name_checksum == checksum && motion.paths.len() == names.len() => {
                (0..names.len()).map(Some).collect()
            }
            None => {
                self.notes.warnings.push(format!(
                    "motion {title:?} names no bones and its checksum does not match the body; left out"
                ));
                return None;
            }
        };
        let unknown = targets.iter().filter(|t| t.is_none()).count();
        if unknown > 0 {
            self.notes.warnings.push(format!(
                "motion {title:?}: {unknown} paths name bones the body does not have; left out"
            ));
        }
        Some(targets)
    }
}
