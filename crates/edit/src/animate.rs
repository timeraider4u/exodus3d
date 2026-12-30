//! A model's motion in the editor (`EDITOR_WORKFLOWS.md` 1.9): its keys
//! and events, and recording a key by moving the model.
//!
//! A motion has one path (spec 6.8). Translation keys are offsets from
//! the model's place at time 0; rotation keys turn it about its origin
//! (spec 5.10). The brushes stay at their time-0 place in the level
//! (FN-006): Animate puts them where the current key has them, the
//! designer moves and turns them, and Stop Animating stores the change as
//! a key and puts them back.

use brush::extras::{Keys, Model, Motion, Path, ROTATION_VALUES, TRANSLATION_VALUES};
use brush::geometry::V3;
use glam::{DMat3, DQuat, DVec3};

use crate::content::BrushId;
use crate::document::{Document, EditError, GroupRequest};
use crate::models::Recording;
use crate::selection::How;
use crate::transform::{Affine, transform_brush};

/// The name of a model motion's one path (spec 6.8).
const PATH_NAME: &str = "PathInfo";
/// Translation key-list code for Hermite curves (spec 5.10), which the
/// sample levels use.
const HERMITE: u32 = 1;
/// Rotation key-list code for slerp (spec 5.10), which the sample levels
/// use.
const SLERP: u32 = 1;
/// Key times closer than this are the same key, in seconds: the old files
/// stored times as 32-bit floats.
pub const SAME_TIME: f64 = 1e-4;

/// A motion with one key at time 0 that does not move (spec 6.8: every
/// model has at least that key).
pub(crate) fn first_motion() -> Motion {
    Motion {
        name: String::new(),
        bone_names: Some(vec![PATH_NAME.to_owned()]),
        events: Vec::new(),
        paths: vec![Path {
            rotation: Some(Keys {
                interpolation: SLERP,
                looped: false,
                keys: vec![vec![0.0, 1.0, 0.0, 0.0, 0.0]],
            }),
            translation: Some(Keys {
                interpolation: HERMITE,
                looped: false,
                keys: vec![vec![0.0, 0.0, 0.0, 0.0]],
            }),
        }],
    }
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < SAME_TIME
}

/// The keys around `time`: the last at or before it and the first after,
/// with how far between them it lies. Keys must hold `n` values.
fn around(keys: &Keys, n: usize, time: f64) -> Option<(&[f64], &[f64], f64)> {
    let usable: Vec<&Vec<f64>> = keys.keys.iter().filter(|k| k.len() > n).collect();
    let after = usable.iter().position(|k| k[0] > time + SAME_TIME);
    let (a, b) = match after {
        Some(0) => (usable[0], usable[0]),
        Some(i) => (usable[i - 1], usable[i]),
        None => (*usable.last()?, *usable.last()?),
    };
    let span = b[0] - a[0];
    let f = if span > 0.0 {
        ((time - a[0]) / span).clamp(0.0, 1.0)
    } else {
        0.0
    };
    Some((&a[1..=n], &b[1..=n], f))
}

/// Where the model is at `time` compared with time 0: linear between
/// translation keys, slerp between rotation keys. Exact at key times.
fn pose_at(model: &Model, time: f64) -> Affine {
    let path = model.motion.as_ref().and_then(|m| m.paths.first());
    let offset = path
        .and_then(|p| p.translation.as_ref())
        .and_then(|k| around(k, TRANSLATION_VALUES, time))
        .map_or(DVec3::ZERO, |(a, b, f)| {
            DVec3::new(a[0], a[1], a[2]).lerp(DVec3::new(b[0], b[1], b[2]), f)
        });
    let turn = path
        .and_then(|p| p.rotation.as_ref())
        .and_then(|k| around(k, ROTATION_VALUES, time))
        .map_or(DQuat::IDENTITY, |(a, b, f)| {
            let q = |v: &[f64]| DQuat::from_xyzw(v[1], v[2], v[3], v[0]).normalize();
            q(a).slerp(q(b), f)
        });
    let o = DVec3::from_array(model.transform.translation);
    let m = DMat3::from_quat(turn);
    Affine {
        m,
        t: o + offset - m * o,
    }
}

/// Puts `key` into `keys` in time order, replacing one at the same time.
fn put(keys: &mut Vec<Vec<f64>>, key: Vec<f64>) {
    keys.retain(|k| k.first().is_none_or(|t| !same(*t, key[0])));
    let at = keys
        .iter()
        .position(|k| k.first().is_some_and(|t| *t > key[0]));
    keys.insert(at.unwrap_or(keys.len()), key);
}

/// Every key time of a model's motion.
pub fn key_times(model: &Model) -> Vec<f64> {
    let mut times: Vec<f64> = Vec::new();
    let paths = model.motion.iter().flat_map(|m| m.paths.iter());
    let lists = paths.flat_map(|p| [p.rotation.as_ref(), p.translation.as_ref()]);
    for t in lists
        .flatten()
        .flat_map(|k| k.keys.iter().filter_map(|k| k.first()))
    {
        if !times.iter().any(|x| same(*x, *t)) {
            times.push(*t);
        }
    }
    times.sort_by(f64::total_cmp);
    times
}

impl Document {
    fn motion_mut(&mut self, name: &str) -> Result<&mut Motion, EditError> {
        let model = self.model_named(name)?;
        if model.locked {
            return Err(EditError::Locked(format!("model {name:?}")));
        }
        let model = self
            .content_mut()
            .model_mut(name)
            .ok_or(EditError::NothingSelected)?;
        Ok(model.motion.get_or_insert_with(first_motion))
    }

    /// Shows the model at one of its key times.
    pub(crate) fn show_key(&mut self, name: &str, time: f64) -> Result<(), EditError> {
        let model = self.model_named(name)?;
        let key = key_times(model).into_iter().find(|t| same(*t, time));
        let key = key.ok_or_else(|| EditError::NotFound(format!("key at {time} s")))?;
        if let Some(model) = self.content_mut().model_mut(name) {
            model.current_key_time = key;
        }
        Ok(())
    }

    /// Deletes the key at `time`; the key at time 0 stays.
    pub(crate) fn delete_key(&mut self, name: &str, time: f64) -> Result<(), EditError> {
        if same(time, 0.0) {
            return Err(EditError::Invalid(
                "the key at time 0 cannot be deleted".to_owned(),
            ));
        }
        let motion = self.motion_mut(name)?;
        let mut found = false;
        for p in &mut motion.paths {
            for keys in [p.rotation.as_mut(), p.translation.as_mut()]
                .into_iter()
                .flatten()
            {
                let before = keys.keys.len();
                keys.keys
                    .retain(|k| k.first().is_none_or(|t| !same(*t, time)));
                found |= keys.keys.len() != before;
            }
        }
        if !found {
            return Err(EditError::NotFound(format!("key at {time} s")));
        }
        if let Some(model) = self.content_mut().model_mut(name)
            && same(model.current_key_time, time)
        {
            model.current_key_time = 0.0;
        }
        Ok(())
    }

    /// Adds an event: a time and a text.
    pub(crate) fn add_event(&mut self, name: &str, time: f64, text: &str) -> Result<(), EditError> {
        if !(time >= 0.0 && time.is_finite()) {
            return Err(EditError::Invalid(
                "an event's time must be 0 or more".to_owned(),
            ));
        }
        let events = &mut self.motion_mut(name)?.events;
        let at = events
            .iter()
            .position(|(t, _)| *t > time)
            .unwrap_or(events.len());
        events.insert(at, (time, text.to_owned()));
        Ok(())
    }

    /// Deletes the event with this time and text.
    pub(crate) fn delete_event(
        &mut self,
        name: &str,
        time: f64,
        text: &str,
    ) -> Result<(), EditError> {
        let events = &mut self.motion_mut(name)?.events;
        let at = events.iter().position(|(t, x)| same(*t, time) && x == text);
        let at = at.ok_or_else(|| EditError::NotFound(format!("event {text:?} at {time} s")))?;
        events.remove(at);
        Ok(())
    }

    fn map_brushes(&mut self, ids: &[BrushId], a: &Affine) {
        let content = self.content_mut();
        for id in ids {
            if let Some(b) = content.brush_mut(*id) {
                transform_brush(b, a);
            }
        }
    }

    /// Animate: puts the model where its current key has it, selects its
    /// brushes and records their moves and turns until Stop Animating.
    pub(crate) fn start_animating(&mut self, name: &str) -> Result<(), EditError> {
        self.motion_mut(name)?;
        let model = self.model_named(name)?;
        let brushes = self.content.model_brushes(model.id);
        if brushes.is_empty() {
            return Err(EditError::Invalid(format!("model {name:?} has no brushes")));
        }
        let pose = pose_at(model, model.current_key_time);
        self.map_brushes(&brushes, &pose);
        self.select(&brushes, &[], How::Replace)?;
        self.recording = Some(Recording {
            model: name.to_owned(),
            pose,
        });
        self.group_request = Some(GroupRequest::Begin);
        Ok(())
    }

    /// Stop Animating: stores where the model is now as its key at `time`
    /// (above 0), replacing a key there only with `replace`, and shows the
    /// model at that key. Animate to Stop is one undo step.
    pub(crate) fn stop_animating(&mut self, time: f64, replace: bool) -> Result<(), EditError> {
        let rec = self.recording.clone().ok_or(EditError::NotRecording)?;
        if !(time > 0.0 && time.is_finite()) {
            return Err(EditError::Invalid(
                "a key's time must be greater than 0".to_owned(),
            ));
        }
        let model = self.model_named(&rec.model)?;
        if !replace && key_times(model).iter().any(|t| same(*t, time)) {
            return Err(EditError::KeyExists(time));
        }
        let o = DVec3::from_array(model.transform.translation);
        let offset: V3 = (DVec3::from_array(rec.pose.apply(o.to_array())) - o).to_array();
        let q = DQuat::from_mat3(&rec.pose.m).normalize();
        let brushes = self.content.model_brushes(model.id);
        let path = self.motion_mut(&rec.model)?.paths.first_mut();
        let path =
            path.ok_or_else(|| EditError::Invalid("the model's motion has no path".to_owned()))?;
        let rotation = path.rotation.get_or_insert_with(|| Keys {
            interpolation: SLERP,
            looped: false,
            keys: Vec::new(),
        });
        put(&mut rotation.keys, vec![time, q.w, q.x, q.y, q.z]);
        let translation = path.translation.get_or_insert_with(|| Keys {
            interpolation: HERMITE,
            looped: false,
            keys: Vec::new(),
        });
        put(
            &mut translation.keys,
            vec![time, offset[0], offset[1], offset[2]],
        );
        self.map_brushes(&brushes, &rec.pose.inverse());
        if let Some(model) = self.content_mut().model_mut(&rec.model) {
            model.current_key_time = time;
        }
        self.recording = None;
        self.group_request = Some(GroupRequest::End);
        Ok(())
    }

    /// Stops recording without a key; the model is as before Animate.
    pub(crate) fn cancel_animating(&mut self) -> Result<(), EditError> {
        self.recording.take().ok_or(EditError::NotRecording)?;
        self.group_request = Some(GroupRequest::Cancel);
        Ok(())
    }
}
