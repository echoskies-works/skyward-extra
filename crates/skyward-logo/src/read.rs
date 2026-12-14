//! Reading the picture the build is given: a PNG, as drawn.
//!
//! Only the shapes a logo is actually exported in are read — grey, grey with
//! transparency, RGB, RGBA — and every one of them comes back as the rows of
//! RGBA the rest of this crate works in. A palette is expanded by the decoder
//! itself before it gets here.

use super::Image;
use anyhow::{Context, Result, bail, ensure};
use png::{ColorType, Transformations};

/// The picture `bytes` holds, its rows as RGBA whatever it was written as.
pub fn from_png(bytes: &[u8]) -> Result<Image> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    // Sixteen-bit channels come down to eight, a palette is expanded to the
    // colours it names, and a grey picture with a transparent colour key
    // gains the alpha it stands for — so what is left to do here is put the
    // channels in RGBA order.
    decoder.set_transformations(Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().context("read the picture's header")?;
    let mut buffer = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer).context("decode the picture")?;
    let raw = &buffer[..info.buffer_size()];
    let (w, h) = (info.width, info.height);
    let pixels = (w as usize) * (h as usize);

    let mut rgba = Vec::with_capacity(pixels * 4);
    match info.color_type {
        ColorType::Rgba => {
            ensure!(raw.len() == pixels * 4, "a {w} by {h} RGBA picture is not {} bytes", raw.len());
            rgba.extend_from_slice(raw);
        }
        ColorType::Rgb => {
            ensure!(raw.len() == pixels * 3, "a {w} by {h} RGB picture is not {} bytes", raw.len());
            for px in raw.as_chunks::<3>().0 {
                rgba.extend_from_slice(&[px[0], px[1], px[2], 0xff]);
            }
        }
        ColorType::Grayscale => {
            ensure!(raw.len() == pixels, "a {w} by {h} grey picture is not {} bytes", raw.len());
            for &grey in raw {
                rgba.extend_from_slice(&[grey, grey, grey, 0xff]);
            }
        }
        ColorType::GrayscaleAlpha => {
            ensure!(raw.len() == pixels * 2, "a {w} by {h} grey picture is not {} bytes", raw.len());
            for px in raw.as_chunks::<2>().0 {
                rgba.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
            }
        }
        other => bail!("a picture in {other:?} is not one this build reads"),
    }
    Ok(Image { w, h, rgba })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encoded(w: u32, h: u32, colour: ColorType, rows: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, w, h);
            encoder.set_color(colour);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            writer.write_image_data(rows).unwrap();
            writer.finish().unwrap();
        }
        out
    }

    #[test]
    fn an_rgba_png_keeps_its_own_alpha() {
        let png = encoded(2, 1, ColorType::Rgba, &[1, 2, 3, 4, 5, 6, 7, 8]);
        let picture = from_png(&png).unwrap();
        assert_eq!((picture.w, picture.h), (2, 1));
        assert_eq!(picture.rgba, [1, 2, 3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn a_grey_png_becomes_three_channels_of_the_same_and_an_opaque_one() {
        let png = encoded(2, 1, ColorType::Grayscale, &[9, 200]);
        let picture = from_png(&png).unwrap();
        assert_eq!(picture.rgba, [9, 9, 9, 0xff, 200, 200, 200, 0xff], "a grey dot is white's quieter brother, not a dark colour");
    }
}
