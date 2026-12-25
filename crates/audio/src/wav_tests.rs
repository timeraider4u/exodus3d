use super::*;

/// Builds a WAVE file from a format chunk body and raw sample bytes,
/// with optional extra chunks before the data.
fn wav(fmt: &[u8], extra: &[(&[u8; 4], &[u8])], data: &[u8]) -> Vec<u8> {
    let mut chunks = Vec::new();
    let mut push = |id: &[u8; 4], body: &[u8]| {
        chunks.extend_from_slice(id);
        chunks.extend_from_slice(&(body.len() as u32).to_le_bytes());
        chunks.extend_from_slice(body);
        if body.len() % 2 == 1 {
            chunks.push(0);
        }
    };
    push(b"fmt ", fmt);
    for (id, body) in extra {
        push(id, body);
    }
    push(b"data", data);
    let mut out = b"RIFF".to_vec();
    out.extend_from_slice(&(4 + chunks.len() as u32).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(&chunks);
    out
}

fn fmt(code: u16, channels: u16, rate: u32, bits: u16) -> Vec<u8> {
    let align = channels * (bits / 8);
    let mut f = Vec::new();
    f.extend_from_slice(&code.to_le_bytes());
    f.extend_from_slice(&channels.to_le_bytes());
    f.extend_from_slice(&rate.to_le_bytes());
    f.extend_from_slice(&(rate * u32::from(align)).to_le_bytes());
    f.extend_from_slice(&align.to_le_bytes());
    f.extend_from_slice(&bits.to_le_bytes());
    f
}

fn extensible(sub: u16, channels: u16, rate: u32, bits: u16) -> Vec<u8> {
    let mut f = fmt(FORMAT_EXTENSIBLE, channels, rate, bits);
    f.extend_from_slice(&22u16.to_le_bytes());
    f.extend_from_slice(&bits.to_le_bytes());
    f.extend_from_slice(&3u32.to_le_bytes());
    f.extend_from_slice(&sub.to_le_bytes());
    f.extend_from_slice(&[0; 14]);
    f
}

#[test]
fn reads_8_bit_mono_as_unsigned() {
    let d = decode(&wav(&fmt(1, 1, 11_025, 8), &[], &[128, 255, 0])).unwrap();
    assert_eq!(d.sample_rate, 11_025);
    assert_eq!(d.channels, 1);
    assert_eq!(
        d.frames,
        vec![[0.0, 0.0], [127.0 / 128.0, 127.0 / 128.0], [-1.0, -1.0]]
    );
}

#[test]
fn reads_16_bit_stereo() {
    let mut data = Vec::new();
    for s in [16_384i16, -32_768, 0, 32_767] {
        data.extend_from_slice(&s.to_le_bytes());
    }
    let d = decode(&wav(&fmt(1, 2, 22_050, 16), &[], &data)).unwrap();
    assert_eq!(d.channels, 2);
    assert_eq!(d.frames, vec![[0.5, -1.0], [0.0, 32_767.0 / 32_768.0]]);
}

#[test]
fn reads_24_and_32_bit_pcm_and_float() {
    let d = decode(&wav(&fmt(1, 1, 8_000, 24), &[], &[0, 0, 0x40, 0, 0, 0xC0])).unwrap();
    assert_eq!(d.frames, vec![[0.5, 0.5], [-0.5, -0.5]]);

    let d = decode(&wav(&fmt(1, 1, 8_000, 32), &[], &i32::MIN.to_le_bytes())).unwrap();
    assert_eq!(d.frames, vec![[-1.0, -1.0]]);

    let mut data = Vec::new();
    for s in [0.25f32, 2.0, f32::NAN, f32::NEG_INFINITY] {
        data.extend_from_slice(&s.to_le_bytes());
    }
    let d = decode(&wav(&fmt(3, 1, 8_000, 32), &[], &data)).unwrap();
    assert_eq!(
        d.frames,
        vec![[0.25, 0.25], [1.0, 1.0], [0.0, 0.0], [-1.0, -1.0]]
    );
}

#[test]
fn reads_the_extensible_header() {
    let data = 16_384i16.to_le_bytes();
    let d = decode(&wav(&extensible(1, 1, 48_000, 16), &[], &data)).unwrap();
    assert_eq!(d.frames, vec![[0.5, 0.5]]);
    let err = decode(&wav(&extensible(2, 1, 48_000, 16), &[], &data)).unwrap_err();
    assert!(matches!(err, WavError::Unsupported { format: 2, .. }));
}

#[test]
fn skips_other_chunks_with_odd_sizes() {
    let file = wav(
        &fmt(1, 1, 8_000, 8),
        &[(b"LIST", b"abc"), (b"cue ", b"")],
        &[200],
    );
    assert_eq!(decode(&file).unwrap().frames.len(), 1);
}

#[test]
fn keeps_whole_frames_of_a_short_data_chunk() {
    let mut file = wav(&fmt(1, 2, 8_000, 16), &[], &[0; 10]);
    // Claim 100 bytes of data while 10 are present, and drop one byte.
    let at = file.len() - 14;
    file[at..at + 4].copy_from_slice(&100u32.to_le_bytes());
    file.pop();
    assert_eq!(decode(&file).unwrap().frames.len(), 2);
}

#[test]
fn reports_bad_files() {
    assert_eq!(decode(b"RIFX\0\0\0\0WAVE"), Err(WavError::NotWav));
    assert_eq!(decode(b"RIFF"), Err(WavError::NotWav));
    assert_eq!(decode(b"RIFF\0\0\0\0WAVE"), Err(WavError::MissingData));
    assert_eq!(decode(b"RIFF\0\0\0\0WAVEfmt"), Err(WavError::Truncated));

    let mut no_fmt = b"RIFF\0\0\0\0WAVE".to_vec();
    no_fmt.extend_from_slice(b"data\x02\0\0\0\0\0");
    assert_eq!(decode(&no_fmt), Err(WavError::MissingFormat));

    let short_fmt = wav(&fmt(1, 1, 8_000, 8)[..10], &[], &[]);
    assert_eq!(decode(&short_fmt), Err(WavError::Truncated));

    let mut big_chunk = b"RIFF\0\0\0\0WAVE".to_vec();
    big_chunk.extend_from_slice(b"LIST\xff\xff\xff\xff");
    assert_eq!(decode(&big_chunk), Err(WavError::Truncated));

    let only_fmt = &wav(&fmt(1, 1, 8_000, 8), &[], &[])[..36];
    assert_eq!(decode(only_fmt), Err(WavError::MissingData));
}

#[test]
fn rejects_formats_it_does_not_read() {
    for (code, channels, bits) in [(2, 1, 4), (1, 6, 16), (1, 0, 16), (1, 1, 12), (3, 1, 64)] {
        let err = decode(&wav(&fmt(code, channels, 8_000, bits), &[], &[])).unwrap_err();
        assert!(matches!(err, WavError::Unsupported { .. }), "{err}");
    }
    let err = decode(&wav(&fmt(1, 1, 0, 16), &[], &[])).unwrap_err();
    assert_eq!(err, WavError::BadFormat("sample rate out of range"));
    let mut f = fmt(1, 2, 8_000, 16);
    f[12] = 3;
    let err = decode(&wav(&f, &[], &[])).unwrap_err();
    assert!(matches!(err, WavError::BadFormat(_)));
}

#[test]
fn never_panics_on_a_cut_file() {
    let file = wav(
        &extensible(1, 2, 22_050, 16),
        &[(b"LIST", b"xyz")],
        &[1; 40],
    );
    for len in 0..file.len() {
        let _ = decode(&file[..len]);
    }
}

#[test]
fn errors_have_messages() {
    let errors = [
        WavError::NotWav,
        WavError::Truncated,
        WavError::MissingFormat,
        WavError::MissingData,
        WavError::BadFormat("x"),
        WavError::Unsupported {
            format: 2,
            bits: 4,
            channels: 1,
        },
    ];
    for e in errors {
        assert!(!e.to_string().is_empty());
    }
}
