use std::io::Cursor;

/// The largest image this crate decodes: 8192 × 8192 pixels.
const MAX_PIXELS: u64 = 8192 * 8192;

/// A decoded image: 8-bit RGBA pixels, row by row from the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// The image's name in the file, if it has one.
    pub name: Option<String>,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width × height × 4` bytes: red, green, blue, alpha. Colour values
    /// are sRGB-encoded, as glTF stores base colour textures.
    pub rgba: Vec<u8>,
}

impl Image {
    /// Decodes a PNG file into RGBA. Grey, palette and 16-bit images are
    /// converted; images larger than 8192 × 8192 are refused.
    pub fn from_png(name: Option<String>, bytes: &[u8]) -> Result<Self, String> {
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
        let (width, height) = {
            let info = reader.info();
            (info.width, info.height)
        };
        if u64::from(width) * u64::from(height) > MAX_PIXELS {
            return Err(format!("{width} × {height} pixels is larger than allowed"));
        }
        let size = reader
            .output_buffer_size()
            .ok_or("the image is too large to decode")?;
        let mut buffer = vec![0; size];
        let frame = reader.next_frame(&mut buffer).map_err(|e| e.to_string())?;
        buffer.truncate(frame.buffer_size());
        let rgba = to_rgba(frame.color_type, &buffer)?;
        Ok(Self {
            name,
            width,
            height,
            rgba,
        })
    }

    /// Encodes the image as an 8-bit RGBA PNG file.
    pub fn to_png(&self) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| e.to_string())?;
        writer
            .write_image_data(&self.rgba)
            .map_err(|e| e.to_string())?;
        writer.finish().map_err(|e| e.to_string())?;
        Ok(out)
    }
}

fn to_rgba(color: png::ColorType, pixels: &[u8]) -> Result<Vec<u8>, String> {
    use png::ColorType;
    let out = match color {
        ColorType::Rgba => pixels.to_vec(),
        ColorType::Rgb => pixels
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, 255])
            .collect(),
        ColorType::GrayscaleAlpha => pixels
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[g, a]| [g, g, g, a])
            .collect(),
        ColorType::Grayscale => pixels.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        ColorType::Indexed => return Err("palette image was not expanded".into()),
    };
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode(width: u32, height: u32, color: png::ColorType, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(color);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(data).unwrap();
        writer.finish().unwrap();
        out
    }

    #[test]
    fn decodes_rgb_grey_and_rgba() {
        let rgb = encode(2, 1, png::ColorType::Rgb, &[1, 2, 3, 4, 5, 6]);
        let image = Image::from_png(None, &rgb).unwrap();
        assert_eq!((image.width, image.height), (2, 1));
        assert_eq!(image.rgba, [1, 2, 3, 255, 4, 5, 6, 255]);

        let grey = encode(1, 1, png::ColorType::GrayscaleAlpha, &[9, 7]);
        assert_eq!(Image::from_png(None, &grey).unwrap().rgba, [9, 9, 9, 7]);

        let rgba = encode(1, 1, png::ColorType::Rgba, &[1, 2, 3, 4]);
        assert_eq!(Image::from_png(None, &rgba).unwrap().rgba, [1, 2, 3, 4]);
    }

    #[test]
    fn png_round_trip() {
        let image = Image {
            name: Some("two".into()),
            width: 2,
            height: 1,
            rgba: vec![1, 2, 3, 4, 250, 251, 252, 253],
        };
        let back = Image::from_png(image.name.clone(), &image.to_png().unwrap()).unwrap();
        assert_eq!(back, image);
        let wrong = Image {
            rgba: vec![0; 3],
            ..image
        };
        assert!(wrong.to_png().is_err());
    }

    #[test]
    fn rejects_garbage() {
        assert!(Image::from_png(None, b"not a png").is_err());
        assert!(Image::from_png(None, &[]).is_err());
    }
}
