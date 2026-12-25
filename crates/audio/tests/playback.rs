//! Playing sounds through a backend that renders into memory
//! (requirements 5.1–5.2).

mod support;

use assets::{AssetPath, MemorySource};
use audio::{AudioError, AudioSettings, LoadError, Mix, PlaySettings, Sound, WavError};
use support::{capture_audio, constant, mean, wav16};

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 2e-3
}

fn once() -> PlaySettings {
    PlaySettings::once(Mix::default())
}

#[test]
fn a_sound_plays_once_and_ends() {
    let mut audio = capture_audio(AudioSettings::default());
    let sound = constant(0.5, 100);
    let playing = audio.play(&sound, once()).unwrap();
    let out = audio.backend_mut().render(200);
    let [l, r] = mean(&out[10..90], 0);
    assert!(close(l, 0.5) && close(r, 0.5), "{l} {r}");
    assert_eq!(mean(&out, 110), [0.0, 0.0]);
    audio.backend_mut().render(1);
    assert!(!playing.is_playing());
}

#[test]
fn a_looping_sound_plays_until_stopped() {
    let mut audio = capture_audio(AudioSettings::default());
    let sound = constant(0.5, 50);
    let mut playing = audio
        .play(&sound, PlaySettings::looping(Mix::default()))
        .unwrap();
    let out = audio.backend_mut().render(300);
    assert!(close(mean(&out, 250)[0], 0.5));
    assert!(playing.is_playing());

    playing.stop();
    audio.backend_mut().render(50);
    let out = audio.backend_mut().render(50);
    assert_eq!(mean(&out, 0), [0.0, 0.0]);
    assert!(!playing.is_playing());
}

#[test]
fn volume_and_pan_shape_the_output() {
    let mut audio = capture_audio(AudioSettings::default());
    let sound = constant(0.5, 1_000);
    let mix = Mix {
        volume: 0.5,
        ..Mix::default()
    };
    let mut playing = audio.play(&sound, PlaySettings::once(mix)).unwrap();
    let out = audio.backend_mut().render(100);
    assert!(close(mean(&out, 20)[0], 0.25));

    playing.set_pan(1.0);
    playing.set_volume(1.0);
    assert_eq!(playing.mix().pan, 1.0);
    audio.backend_mut().render(50);
    let [l, r] = mean(&audio.backend_mut().render(100), 0);
    assert!(l.abs() < 1e-3 && r > 0.5, "{l} {r}");

    playing.set_pan(-1.0);
    audio.backend_mut().render(50);
    let [l, r] = mean(&audio.backend_mut().render(100), 0);
    assert!(r.abs() < 1e-3 && l > 0.5, "{l} {r}");

    playing.set_volume(0.0);
    audio.backend_mut().render(50);
    assert_eq!(mean(&audio.backend_mut().render(100), 0), [0.0, 0.0]);
}

#[test]
fn rate_changes_how_long_a_sound_plays() {
    let mut audio = capture_audio(AudioSettings::default());
    let sound = constant(0.5, 200);
    let fast = Mix {
        rate: 2.0,
        ..Mix::default()
    };
    let mut playing = audio.play(&sound, PlaySettings::once(fast)).unwrap();
    let out = audio.backend_mut().render(150);
    assert!(close(mean(&out[10..90], 0)[0], 0.5));
    assert_eq!(mean(&out, 110), [0.0, 0.0]);
    assert!(!playing.is_playing());
    // Changing a stopped sound does no harm.
    playing.set_rate(0.5);
    assert_eq!(playing.mix().rate, 0.5);
}

#[test]
fn many_sounds_play_at_once() {
    let mut audio = capture_audio(AudioSettings::default());
    let sound = constant(0.01, 500);
    let handles: Vec<_> = (0..64)
        .map(|_| audio.play(&sound, once()).unwrap())
        .collect();
    let out = audio.backend_mut().render(100);
    assert!(close(mean(&out, 20)[0], 0.64));
    assert!(handles.iter().all(|h| h.is_playing()));
}

#[test]
fn the_sound_limit_is_reported() {
    let mut audio = capture_audio(AudioSettings { max_sounds: 2 });
    let sound = constant(0.1, 100);
    let _a = audio.play(&sound, once()).unwrap();
    let _b = audio.play(&sound, once()).unwrap();
    assert_eq!(
        audio.play(&sound, once()).unwrap_err(),
        AudioError::TooManySounds
    );
}

#[test]
fn master_volume_and_mute_apply_to_every_sound() {
    let mut audio = capture_audio(AudioSettings::default());
    let sound = constant(0.5, 2_000);
    let _p = audio.play(&sound, once()).unwrap();
    audio.set_master_volume(0.5);
    audio.backend_mut().render(50);
    assert!(close(mean(&audio.backend_mut().render(100), 0)[0], 0.25));

    audio.set_muted(true);
    assert!(audio.is_muted());
    assert_eq!(audio.master_volume(), 0.5);
    audio.backend_mut().render(50);
    assert_eq!(mean(&audio.backend_mut().render(100), 0), [0.0, 0.0]);

    audio.set_muted(false);
    audio.set_master_volume(7.0);
    assert_eq!(audio.master_volume(), 1.0);
    audio.backend_mut().render(50);
    assert!(close(mean(&audio.backend_mut().render(100), 0)[0], 0.5));
    assert!(format!("{audio:?}").contains("master_volume"));
}

#[test]
fn stereo_sounds_keep_their_sides() {
    let mut audio = capture_audio(AudioSettings::default());
    let samples: Vec<f32> = (0..200).flat_map(|_| [0.5, -0.25]).collect();
    let sound = Sound::from_wav(&wav16(2, &samples)).unwrap();
    assert_eq!((sound.channels(), sound.frames()), (2, 200));
    let _p = audio.play(&sound, once()).unwrap();
    let [l, r] = mean(&audio.backend_mut().render(100)[10..90], 0);
    assert!(close(l, 0.5) && close(r, -0.25), "{l} {r}");
}

#[test]
fn mix_values_are_clamped() {
    let wild = Mix {
        volume: f32::NAN,
        pan: -9.0,
        rate: -1.0,
    };
    assert_eq!(
        wild.clamped(),
        Mix {
            volume: 1.0,
            pan: -1.0,
            rate: 0.0
        }
    );
}

#[test]
fn sounds_load_through_an_asset_source() {
    let good = AssetPath::new("sounds/beep.wav").unwrap();
    let bad = AssetPath::new("sounds/text.wav").unwrap();
    let missing = AssetPath::new("sounds/none.wav").unwrap();
    let source = MemorySource::new()
        .with(good.clone(), wav16(1, &[0.5; 250]))
        .with(bad.clone(), b"hello".to_vec());

    let sound = pollster::block_on(Sound::load(&source, &good)).unwrap();
    assert_eq!(sound.sample_rate(), support::RATE);
    assert_eq!(sound.duration().as_millis(), 250);
    assert!(format!("{sound:?}").contains("frames: 250"));

    let err = pollster::block_on(Sound::load(&source, &bad)).unwrap_err();
    assert_eq!(
        err,
        LoadError::Wav {
            path: bad,
            error: WavError::NotWav
        }
    );
    assert!(err.to_string().contains("sounds/text.wav"));
    assert!(std::error::Error::source(&err).is_some());

    let err = pollster::block_on(Sound::load(&source, &missing)).unwrap_err();
    assert!(matches!(err, LoadError::Asset(_)));
    assert!(err.to_string().contains("none.wav"));
    assert!(std::error::Error::source(&err).is_some());
}

#[test]
fn audio_errors_have_messages() {
    assert!(
        AudioError::Device("no device".into())
            .to_string()
            .contains("no device")
    );
    assert!(!AudioError::TooManySounds.to_string().is_empty());
}
