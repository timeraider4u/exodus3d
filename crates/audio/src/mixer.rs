//! Playing sounds: the [`Audio`] output and the handles of playing sounds.

use std::fmt;

use kira::backend::Backend;
use kira::sound::PlaybackState;
use kira::sound::static_sound::StaticSoundHandle;
use kira::track::MainTrackBuilder;
use kira::{
    AudioManager, AudioManagerSettings, Capacities, Decibels, DefaultBackend, Panning,
    PlaybackRate, Tween,
};

use crate::Sound;

/// How many sounds may play at once unless [`AudioSettings`] says otherwise.
pub const DEFAULT_MAX_SOUNDS: usize = 256;

/// Frames kira mixes between updates of its parameters: kira's default.
const INTERNAL_BUFFER_SIZE: usize = 128;

/// Volume, pan and playback rate of a playing sound, as requirement 5.1
/// gives them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mix {
    /// Loudness from 0 (silent) to 1 (as recorded), as a linear factor on
    /// the samples.
    pub volume: f32,
    /// From −1 (left only) through 0 (centre) to +1 (right only).
    pub pan: f32,
    /// Playback speed, 1 = as recorded; 2 plays twice as fast and an octave
    /// higher. Values below 0 count as 0.
    pub rate: f32,
}

impl Default for Mix {
    fn default() -> Self {
        Self {
            volume: 1.0,
            pan: 0.0,
            rate: 1.0,
        }
    }
}

impl Mix {
    /// Clamps each value into its range; values that are not numbers take
    /// their default.
    #[must_use]
    pub fn clamped(self) -> Self {
        let pick = |v: f32, default: f32, lo: f32, hi: f32| {
            if v.is_nan() { default } else { v.clamp(lo, hi) }
        };
        Self {
            volume: pick(self.volume, 1.0, 0.0, 1.0),
            pan: pick(self.pan, 0.0, -1.0, 1.0),
            rate: pick(self.rate, 1.0, 0.0, f32::MAX),
        }
    }
}

/// How to play a sound: once or looping, and with which [`Mix`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PlaySettings {
    /// Volume, pan and rate to start with.
    pub mix: Mix,
    /// Start again from the beginning at the end, until stopped.
    pub looping: bool,
}

impl PlaySettings {
    /// Plays the sound once.
    pub fn once(mix: Mix) -> Self {
        Self {
            mix,
            looping: false,
        }
    }

    /// Plays the sound over and over until it is stopped.
    pub fn looping(mix: Mix) -> Self {
        Self { mix, looping: true }
    }
}

/// Settings for opening the audio output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioSettings {
    /// How many sounds may play at once (requirement 5.2). Playing more
    /// gives [`AudioError::TooManySounds`].
    pub max_sounds: usize,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            max_sounds: DEFAULT_MAX_SOUNDS,
        }
    }
}

/// Why audio could not start, or a sound could not play.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AudioError {
    /// The sound device could not be opened.
    Device(String),
    /// [`AudioSettings::max_sounds`] sounds are already playing.
    TooManySounds,
}

impl fmt::Display for AudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Device(why) => write!(f, "cannot open the sound device: {why}"),
            Self::TooManySounds => f.write_str("too many sounds are playing"),
        }
    }
}

impl std::error::Error for AudioError {}

/// The audio output: plays many sounds at once, with a master volume and a
/// mute switch (requirements 5.1–5.2).
///
/// In a browser, create it only after the player has clicked or pressed a
/// key: browsers keep audio silent until then (`docs/BRIEF.md`).
///
/// The backend `B` is the sound device by default. Tests and tools pass
/// another [`Backend`] to render the mix themselves.
pub struct Audio<B: Backend = DefaultBackend> {
    manager: AudioManager<B>,
    master_volume: f32,
    muted: bool,
}

impl<B: Backend> fmt::Debug for Audio<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Audio")
            .field("master_volume", &self.master_volume)
            .field("muted", &self.muted)
            .finish_non_exhaustive()
    }
}

impl Audio {
    /// Opens the default sound device.
    pub fn new() -> Result<Self, AudioError> {
        Self::with_backend(AudioSettings::default(), Default::default())
    }
}

impl<B: Backend> Audio<B> {
    /// Opens audio output through a chosen backend.
    pub fn with_backend(
        settings: AudioSettings,
        backend_settings: B::Settings,
    ) -> Result<Self, AudioError>
    where
        B::Error: fmt::Display,
    {
        let manager = AudioManager::<B>::new(AudioManagerSettings {
            main_track_builder: MainTrackBuilder::new().sound_capacity(settings.max_sounds),
            backend_settings,
            capacities: Capacities::default(),
            internal_buffer_size: INTERNAL_BUFFER_SIZE,
        })
        .map_err(|e| AudioError::Device(e.to_string()))?;
        Ok(Self {
            manager,
            master_volume: 1.0,
            muted: false,
        })
    }

    /// Starts a sound. The returned handle changes or stops it; dropping the
    /// handle lets the sound play on to its end.
    pub fn play(&mut self, sound: &Sound, settings: PlaySettings) -> Result<Playing, AudioError> {
        let mix = settings.mix.clamped();
        let mut data = sound
            .data
            .volume(decibels(mix.volume))
            .panning(Panning(mix.pan))
            .playback_rate(PlaybackRate(f64::from(mix.rate)));
        if settings.looping {
            data = data.loop_region(..);
        }
        let handle = self
            .manager
            .play(data)
            .map_err(|_| AudioError::TooManySounds)?;
        Ok(Playing { handle, mix })
    }

    /// The master volume, from 0 to 1, that scales every sound.
    pub fn master_volume(&self) -> f32 {
        self.master_volume
    }

    /// Sets the master volume, from 0 to 1. It is kept while muted.
    pub fn set_master_volume(&mut self, volume: f32) {
        self.master_volume = Mix {
            volume,
            ..Mix::default()
        }
        .clamped()
        .volume;
        self.apply_master();
    }

    /// Whether all sound is muted.
    pub fn is_muted(&self) -> bool {
        self.muted
    }

    /// Mutes or unmutes all sound, keeping the master volume.
    pub fn set_muted(&mut self, muted: bool) {
        self.muted = muted;
        self.apply_master();
    }

    /// The backend, for tests and tools that drive it themselves.
    pub fn backend_mut(&mut self) -> &mut B {
        self.manager.backend_mut()
    }

    fn apply_master(&mut self) {
        let volume = if self.muted { 0.0 } else { self.master_volume };
        self.manager
            .main_track()
            .set_volume(decibels(volume), Tween::default());
    }
}

/// Converts a linear volume (0–1) to kira's decibels; 0 is silence.
fn decibels(volume: f32) -> Decibels {
    if volume > 0.0 {
        Decibels((20.0 * volume.log10()).max(Decibels::SILENCE.0))
    } else {
        Decibels::SILENCE
    }
}

/// A sound that is playing, or has played.
#[derive(Debug)]
pub struct Playing {
    handle: StaticSoundHandle,
    mix: Mix,
}

impl Playing {
    /// The volume, pan and rate last set.
    pub fn mix(&self) -> Mix {
        self.mix
    }

    /// Changes volume, pan and rate together. Changes glide over 10 ms, so
    /// that they do not click.
    #[expect(
        clippy::float_cmp,
        reason = "only a value that changed at all is sent to the sound device"
    )]
    pub fn set_mix(&mut self, mix: Mix) {
        let mix = mix.clamped();
        let tween = Tween::default();
        if mix.volume != self.mix.volume {
            self.handle.set_volume(decibels(mix.volume), tween);
        }
        if mix.pan != self.mix.pan {
            self.handle.set_panning(Panning(mix.pan), tween);
        }
        if mix.rate != self.mix.rate {
            self.handle
                .set_playback_rate(PlaybackRate(f64::from(mix.rate)), tween);
        }
        self.mix = mix;
    }

    /// Changes the volume, from 0 to 1.
    pub fn set_volume(&mut self, volume: f32) {
        self.set_mix(Mix { volume, ..self.mix });
    }

    /// Changes the pan, from −1 (left) to +1 (right).
    pub fn set_pan(&mut self, pan: f32) {
        self.set_mix(Mix { pan, ..self.mix });
    }

    /// Changes the playback rate, 1 = as recorded.
    pub fn set_rate(&mut self, rate: f32) {
        self.set_mix(Mix { rate, ..self.mix });
    }

    /// Stops the sound, fading it out over 10 ms.
    pub fn stop(&mut self) {
        self.handle.stop(Tween::default());
    }

    /// Whether the sound is still playing: false once it has reached its
    /// end or been stopped.
    pub fn is_playing(&self) -> bool {
        self.handle.state() != PlaybackState::Stopped
    }
}
