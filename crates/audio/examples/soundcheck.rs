//! Decodes every `.wav` file in a folder and reports its format, to check
//! the decoder on real files; optionally plays one on the sound device:
//!
//! ```text
//! cargo run --release -p audio --example soundcheck -- <folder> [file.wav]
//! ```
//!
//! With a file name, the sound plays three times on the default device:
//! centred, panned hard left and hard right, then once more at half and
//! double rate, and the example reports whether each play ended.

#![expect(clippy::print_stdout, reason = "this example reports to the terminal")]

use std::time::{Duration, Instant};

use assets::{AssetPath, DiskSource};
use audio::{Audio, Mix, PlaySettings, Sound};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (folder, play) = match args.as_slice() {
        [f] => (f, None),
        [f, p] => (f, Some(p)),
        _ => return Err("usage: soundcheck <folder> [file.wav]".into()),
    };
    let source = DiskSource::new(folder);
    let mut names: Vec<String> = std::fs::read_dir(folder)?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.to_ascii_lowercase().ends_with(".wav"))
        .collect();
    names.sort();

    let (mut ok, mut failed) = (0, 0);
    let clock = Instant::now();
    for name in &names {
        match pollster::block_on(Sound::load(&source, &AssetPath::new(name)?)) {
            Ok(s) => {
                ok += 1;
                println!(
                    "{name:24} {} Hz, {} channel(s), {:>6} frames, {:.2} s",
                    s.sample_rate(),
                    s.channels(),
                    s.frames(),
                    s.duration().as_secs_f32()
                );
            }
            Err(e) => {
                failed += 1;
                println!("{name:24} FAILED: {e}");
            }
        }
    }
    println!(
        "{ok} decoded, {failed} failed, in {:.1} ms",
        clock.elapsed().as_secs_f64() * 1e3
    );

    if let Some(name) = play {
        let sound = pollster::block_on(Sound::load(&source, &AssetPath::new(name)?))?;
        let mut audio = Audio::new()?;
        for (label, pan, rate) in [
            ("centre", 0.0, 1.0),
            ("left", -1.0, 1.0),
            ("right", 1.0, 1.0),
            ("half rate", 0.0, 0.5),
            ("double rate", 0.0, 2.0),
        ] {
            let mix = Mix {
                volume: 0.8,
                pan,
                rate,
            };
            let playing = audio.play(&sound, PlaySettings::once(mix))?;
            let wait = sound.duration().div_f32(rate) + Duration::from_millis(300);
            std::thread::sleep(wait);
            println!(
                "played {label}: {}",
                if playing.is_playing() {
                    "still playing"
                } else {
                    "ended"
                }
            );
        }
    }
    Ok(())
}
