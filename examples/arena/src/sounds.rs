//! The game's sounds, synthesised by code (see `ASSETS.md`). Each is
//! written as a `.wav` file in memory and read back by the engine's own
//! decoder, as a sound from disk would be.

use std::f32::consts::TAU;

use audio::Sound;

/// Samples per second of every sound.
const SAMPLE_RATE: u32 = 22_050;
/// Bits per sample: signed 16-bit PCM.
const BITS: u16 = 16;
/// Bytes per sample.
const SAMPLE_BYTES: u16 = BITS / 8;
/// One channel: mono.
const CHANNELS: u16 = 1;
/// Bytes of a RIFF chunk's header: its four-letter name and its length.
const CHUNK_HEADER: u32 = 8;
/// Bytes of the form type "WAVE" after the RIFF header.
const FORM_TYPE: u32 = 4;
/// Bytes of the `fmt ` chunk's data for PCM.
const FMT_LEN: u32 = 16;
/// The `fmt ` chunk's format tag for integer PCM.
const FORMAT_PCM: u16 = 1;

/// Door: a low buzzing hum, its pitch in Hz, length in seconds.
const DOOR_HZ: f32 = 70.0;
const DOOR_SECONDS: f32 = 1.0;
/// Lift: a deeper hum that rises from the first pitch to the second.
const LIFT_HZ: (f32, f32) = (50.0, 80.0);
const LIFT_SECONDS: f32 = 1.6;
/// Loudness of a hum's fundamental and its first two overtones.
const OVERTONES: [f32; 3] = [1.0, 0.5, 0.25];
/// How much hiss is mixed into the hums, 0 to 1.
const HISS: f32 = 0.2;
/// Seconds over which a hum fades in and out.
const HUM_FADE: (f32, f32) = (0.08, 0.3);
/// Crystal: two bell tones, the second a fifth above, starting a little
/// later; each fades with this time constant in seconds.
const CHIME_HZ: f32 = 988.0;
const FIFTH: f32 = 1.5;
const CHIME_DELAY: f32 = 0.07;
const CHIME_DECAY: f32 = 0.09;
const CHIME_SECONDS: f32 = 0.45;
/// Round won: a rising major arpeggio, in semitones above the first note.
const FANFARE_HZ: f32 = 523.25;
const FANFARE_STEPS: [f32; 4] = [0.0, 4.0, 7.0, 12.0];
const FANFARE_NOTE: f32 = 0.14;
const SEMITONES_PER_OCTAVE: f32 = 12.0;
/// Peak loudness of every sound, below full scale to leave headroom.
const PEAK: f32 = 0.7;

/// Every sound of the game.
pub(crate) struct Sounds {
    /// A door starts to move.
    pub(crate) door: Sound,
    /// The lift starts to move.
    pub(crate) lift: Sound,
    /// A crystal is picked up.
    pub(crate) crystal: Sound,
    /// The last crystal is picked up.
    pub(crate) fanfare: Sound,
}

impl Sounds {
    /// Synthesises every sound.
    pub(crate) fn new() -> Result<Self, String> {
        let load = |samples: Vec<f32>| Sound::from_wav(&wav(&samples)).map_err(|e| e.to_string());
        Ok(Self {
            door: load(hum(DOOR_HZ, DOOR_HZ, DOOR_SECONDS))?,
            lift: load(hum(LIFT_HZ.0, LIFT_HZ.1, LIFT_SECONDS))?,
            crystal: load(chime())?,
            fanfare: load(fanfare())?,
        })
    }
}

fn seconds_to_samples(seconds: f32) -> usize {
    (seconds * SAMPLE_RATE as f32) as usize
}

/// Repeatable white noise from −1 to 1.
struct Hiss(u32);

impl Hiss {
    /// One step of the 32-bit xorshift generator.
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// A buzzing hum (a fundamental and two overtones, with hiss) whose pitch
/// slides from `from` to `to` Hz, fading in and out.
fn hum(from: f32, to: f32, seconds: f32) -> Vec<f32> {
    let n = seconds_to_samples(seconds);
    let mut hiss = Hiss(1);
    let mut phase = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            phase += TAU * (from + (to - from) * t / seconds) / SAMPLE_RATE as f32;
            let tone: f32 = (1..)
                .zip(OVERTONES)
                .map(|(n, weight)| weight * (n as f32 * phase).sin())
                .sum::<f32>()
                / OVERTONES.iter().sum::<f32>();
            let fade = (t / HUM_FADE.0)
                .min((seconds - t) / HUM_FADE.1)
                .clamp(0.0, 1.0);
            (tone * (1.0 - HISS) + hiss.next() * HISS) * fade * PEAK
        })
        .collect()
}

/// Two bell tones, the second a fifth higher and slightly later.
fn chime() -> Vec<f32> {
    (0..seconds_to_samples(CHIME_SECONDS))
        .map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            let bell = |hz: f32, start: f32| {
                let t = t - start;
                if t < 0.0 {
                    0.0
                } else {
                    (TAU * hz * t).sin() * (-t / CHIME_DECAY).exp()
                }
            };
            (bell(CHIME_HZ, 0.0) + bell(CHIME_HZ * FIFTH, CHIME_DELAY)) * 0.5 * PEAK
        })
        .collect()
}

/// A rising arpeggio, each note fading before the next.
fn fanfare() -> Vec<f32> {
    let note = seconds_to_samples(FANFARE_NOTE);
    let mut out = Vec::with_capacity(note * FANFARE_STEPS.len());
    for step in FANFARE_STEPS {
        let hz = FANFARE_HZ * 2f32.powf(step / SEMITONES_PER_OCTAVE);
        out.extend((0..note).map(|i| {
            let t = i as f32 / SAMPLE_RATE as f32;
            (TAU * hz * t).sin() * (1.0 - t / FANFARE_NOTE) * PEAK
        }));
    }
    out
}

/// A mono 16-bit PCM `.wav` file holding `samples` (−1 to 1).
fn wav(samples: &[f32]) -> Vec<u8> {
    let data_len = u32::try_from(samples.len() * usize::from(SAMPLE_BYTES)).unwrap_or(u32::MAX);
    let block = CHANNELS * SAMPLE_BYTES;
    let mut out = Vec::new();
    out.extend_from_slice(b"RIFF");
    let riff_len = FORM_TYPE + CHUNK_HEADER + FMT_LEN + CHUNK_HEADER + data_len;
    out.extend_from_slice(&riff_len.to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&FMT_LEN.to_le_bytes());
    out.extend_from_slice(&FORMAT_PCM.to_le_bytes());
    out.extend_from_slice(&CHANNELS.to_le_bytes());
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * u32::from(block)).to_le_bytes());
    out.extend_from_slice(&block.to_le_bytes());
    out.extend_from_slice(&BITS.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let value = (s.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16;
        out.extend_from_slice(&value.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_decodes_with_its_length() {
        let sounds = Sounds::new().unwrap();
        assert_eq!(sounds.door.sample_rate(), SAMPLE_RATE);
        assert_eq!(sounds.door.channels(), CHANNELS);
        assert_eq!(sounds.door.frames(), seconds_to_samples(DOOR_SECONDS));
        assert_eq!(sounds.lift.frames(), seconds_to_samples(LIFT_SECONDS));
        assert_eq!(sounds.crystal.frames(), seconds_to_samples(CHIME_SECONDS));
        let notes = seconds_to_samples(FANFARE_NOTE) * FANFARE_STEPS.len();
        assert_eq!(sounds.fanfare.frames(), notes);
    }

    #[test]
    fn sounds_stay_below_full_scale_and_are_not_silent() {
        for samples in [hum(DOOR_HZ, DOOR_HZ, DOOR_SECONDS), chime(), fanfare()] {
            let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
            assert!(peak > 0.1 && peak <= 1.0, "{peak}");
        }
    }
}
