//! Sound, built on kira.
//!
//! - [`Sound`] is a `.wav` file decoded into memory, loaded through an
//!   [`assets::AssetSource`] like every other asset; this crate opens no
//!   files. Sounds are never streamed, since browsers cannot stream them.
//! - [`Audio`] is the output. It plays many sounds at once, once or looping,
//!   with a [`Mix`] of volume, pan and playback rate that can change while
//!   they play (requirements 5.1–5.2 of `ENGINE_REQUIREMENTS.md`), under a
//!   master volume and a mute switch.
//! - [`Listener::hear`] is the positional helper of requirement 5.3: it
//!   gives the [`Mix`] of a sound at a place in the world. The game says
//!   whether the line to the sound is blocked. The visibility test of 5.3
//!   is left out, because converted levels carry no visibility data.
//!
//! In a browser, create [`Audio`] only after the first click or key press.
//!
//! Coordinates are those of the `scene` crate: right-handed, Y up, metres.

mod mixer;
mod positional;
mod sound;
mod wav;

pub use mixer::{Audio, AudioError, AudioSettings, DEFAULT_MAX_SOUNDS, Mix, PlaySettings, Playing};
pub use positional::{Emitter, Listener, SPEED_OF_SOUND};
pub use sound::{LoadError, Sound};
pub use wav::WavError;

/// Re-exported so that users of this crate name the same math types.
pub use glam;
/// Re-exported for [`Audio::with_backend`]: its backends and settings.
pub use kira::backend;
