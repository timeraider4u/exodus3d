//! Mip levels made on the CPU, so that no compute or render pass is
//! needed for them (WebGL2 has no compute shaders).

/// Each level of an RGBA8 image, halving until 1 × 1. `rgba` must hold
/// `width × height × 4` bytes. Colour is averaged in sRGB space, which is
/// close enough for mip levels; alpha is averaged linearly.
pub(crate) fn chain(width: u32, height: u32, rgba: &[u8]) -> Vec<(u32, u32, Vec<u8>)> {
    let mut levels = vec![(width, height, rgba.to_vec())];
    while let Some((w, h, pixels)) = levels.last() {
        if *w <= 1 && *h <= 1 {
            break;
        }
        let next = half(*w, *h, pixels);
        levels.push(next);
    }
    levels
}

/// The next smaller level: each pixel the average of up to 2 × 2 pixels.
pub(crate) fn half(width: u32, height: u32, rgba: &[u8]) -> (u32, u32, Vec<u8>) {
    let (nw, nh) = ((width / 2).max(1), (height / 2).max(1));
    let pixel = |x: u32, y: u32| -> [u8; 4] {
        let x = x.min(width.saturating_sub(1));
        let y = y.min(height.saturating_sub(1));
        let i = ((y * width + x) * 4) as usize;
        rgba.get(i..i + 4)
            .and_then(|p| p.try_into().ok())
            .unwrap_or([0; 4])
    };
    let mut out = Vec::with_capacity((nw * nh * 4) as usize);
    for y in 0..nh {
        for x in 0..nw {
            let (x0, y0) = (x * 2, y * 2);
            let (x1, y1) = (
                if width > 1 { x0 + 1 } else { x0 },
                if height > 1 { y0 + 1 } else { y0 },
            );
            let samples = [pixel(x0, y0), pixel(x1, y0), pixel(x0, y1), pixel(x1, y1)];
            for c in 0..4 {
                let sum: u32 = samples.iter().map(|s| u32::from(s[c])).sum();
                out.push(((sum + 2) / 4) as u8);
            }
        }
    }
    (nw, nh, out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halves_down_to_one_pixel() {
        let rgba: Vec<u8> = [
            [0, 0, 0, 255],
            [255, 255, 255, 255],
            [255, 0, 0, 0],
            [0, 0, 255, 0],
        ]
        .concat()
        .repeat(2);
        // 4 × 2 image
        let levels = chain(4, 2, &rgba);
        let sizes: Vec<(u32, u32)> = levels.iter().map(|(w, h, _)| (*w, *h)).collect();
        assert_eq!(sizes, [(4, 2), (2, 1), (1, 1)]);
        assert_eq!(levels[1].2, [128, 128, 128, 255, 128, 0, 128, 0]);
        assert_eq!(levels[2].2.len(), 4);
    }

    #[test]
    fn odd_and_thin_images() {
        let (w, h, out) = half(1, 3, &[10, 10, 10, 10, 30, 30, 30, 30, 50, 50, 50, 50]);
        assert_eq!((w, h), (1, 1));
        assert_eq!(out, [20, 20, 20, 20]);
        assert_eq!(chain(1, 1, &[1, 2, 3, 4]).len(), 1);
    }
}
