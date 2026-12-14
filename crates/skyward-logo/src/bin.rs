//! `SWLG`: the logo as the ramdisk carries it.
//!
//! Sixteen bytes and then the rows: four of magic, one of version, one of
//! flags, two kept at zero, then the width and the height, then the pixels
//! the picture is `w * h` of. Little-endian, stacking up as everything else
//! the phone's own tools write does.
//!
//! The flags byte is where a second form would be named — a row-run encoding
//! of the same pixels, should the plain one ever be too big for a ramdisk.
//! A build that does not know the flag refuses the file rather than guessing.

use super::Image;
use anyhow::{Context, Result, ensure};

pub const MAGIC: [u8; 4] = *b"SWLG";
pub const VERSION: u8 = 1;
/// The magic, the version, the flags, two bytes kept, the width and height.
pub const HEADER: usize = 16;

impl Image {
    /// This picture as the ramdisk carries it.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER + self.rgba.len());
        out.extend_from_slice(&MAGIC);
        out.push(VERSION);
        out.push(0);
        out.extend_from_slice(&[0, 0]);
        out.extend_from_slice(&self.w.to_le_bytes());
        out.extend_from_slice(&self.h.to_le_bytes());
        out.extend_from_slice(&self.rgba);
        out
    }

    /// The picture `bytes` carries, refusing anything not written as above.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() >= HEADER, "{} bytes is shorter than the {HEADER}-byte header", bytes.len());
        ensure!(bytes[..4] == MAGIC, "the magic is {:?}, not SWLG", &bytes[..4]);
        let version = bytes[4];
        ensure!(version == VERSION, "the logo is version {version}, and this build reads {VERSION}");
        let flags = bytes[5];
        ensure!(flags == 0, "the logo asks for form {flags}, which this build does not know");
        let w = u32::from_le_bytes(bytes[8..12].try_into().expect("four bytes"));
        let h = u32::from_le_bytes(bytes[12..16].try_into().expect("four bytes"));
        let len = (w as usize)
            .checked_mul(h as usize)
            .and_then(|n| n.checked_mul(4))
            .with_context(|| format!("{w} by {h} is not a picture"))?;
        ensure!(bytes.len() == HEADER + len, "{} bytes does not hold {w} by {h}", bytes.len());
        Ok(Image { w, h, rgba: bytes[HEADER..].to_vec() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_picture() -> Image {
        let mut image = Image::blank(3, 2);
        for (i, px) in image.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            px[0] = i as u8;
        }
        image
    }

    #[test]
    fn a_picture_survives_the_ramdisk_and_back() {
        let picture = a_picture();
        let bytes = picture.encode();
        assert_eq!(bytes.len(), HEADER + 3 * 2 * 4);
        assert_eq!(Image::decode(&bytes).unwrap(), picture);
    }

    #[test]
    fn a_shorter_or_unmarked_file_is_refused_rather_than_read_as_a_picture() {
        let bytes = a_picture().encode();
        assert!(Image::decode(&bytes[..HEADER - 1]).is_err(), "a header is all there is to read");
        let mut wrong = bytes.clone();
        wrong[0] = b'X';
        assert!(Image::decode(&wrong).is_err(), "the magic says what the file is");
        let cut = &bytes[..bytes.len() - 1];
        assert!(Image::decode(cut).is_err(), "a row short is not a smaller picture");
        let mut newer = bytes;
        newer[4] = VERSION + 1;
        assert!(Image::decode(&newer).is_err(), "a version this build does not know is not guessed at");
    }
}
