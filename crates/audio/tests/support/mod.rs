//! A backend that renders the mix into memory, and generated test sounds.

#![allow(
    dead_code,
    unreachable_pub,
    reason = "each test file uses a different part of this module"
)]

use audio::backend::{Backend, Renderer};
use audio::{Audio, AudioSettings, Sound};

/// Output rate of the capture backend. Test sounds use the same rate, so
/// that no resampling blurs the samples.
pub const RATE: u32 = 1_000;

/// Renders kira's mix on demand instead of sending it to a device.
pub struct Capture {
    renderer: Option<Renderer>,
}

impl Backend for Capture {
    type Settings = ();
    type Error = String;

    fn setup(_: (), _internal_buffer_size: usize) -> Result<(Self, u32), String> {
        Ok((Self { renderer: None }, RATE))
    }

    fn start(&mut self, renderer: Renderer) -> Result<(), String> {
        self.renderer = Some(renderer);
        Ok(())
    }
}

impl Capture {
    /// Renders `frames` stereo frames as `[left, right]` pairs.
    pub fn render(&mut self, frames: usize) -> Vec<[f32; 2]> {
        let renderer = self.renderer.as_mut().expect("backend started");
        renderer.on_start_processing();
        let mut out = vec![0.0; frames * 2];
        renderer.process(&mut out, 2);
        out.as_chunks::<2>().0.to_vec()
    }
}

/// Audio output into a [`Capture`] backend.
pub fn capture_audio(settings: AudioSettings) -> Audio<Capture> {
    Audio::<Capture>::with_backend(settings, ()).expect("capture backend opens")
}

/// Builds a 16-bit PCM `.wav` file from samples in −1 … +1.
pub fn wav16(channels: u16, samples: &[f32]) -> Vec<u8> {
    let data: Vec<u8> = samples
        .iter()
        .flat_map(|s| ((s * 32_767.0) as i16).to_le_bytes())
        .collect();
    let align = channels * 2;
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * u32::from(align)).to_le_bytes());
    out.extend_from_slice(&align.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&data);
    out
}

/// A mono sound holding the constant value `level` for `frames` frames.
pub fn constant(level: f32, frames: usize) -> Sound {
    Sound::from_wav(&wav16(1, &vec![level; frames])).expect("test sound decodes")
}

/// Mean of each side over the frames from `from` on.
pub fn mean(frames: &[[f32; 2]], from: usize) -> [f32; 2] {
    let tail = &frames[from..];
    let n = tail.len() as f32;
    let (l, r) = tail
        .iter()
        .fold((0.0, 0.0), |(l, r), f| (l + f[0], r + f[1]));
    [l / n, r / n]
}
