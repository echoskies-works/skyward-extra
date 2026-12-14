//! The logo the watcher shows while the system is still coming up.
//!
//! One picture, made once per phone at build time: a PNG is read and scaled
//! to the phone's own width there, and the ramdisk carries the result in this
//! crate's own format, rows of RGBA. The watcher only decodes that and paints
//! it onto a black screen, so `png` is behind a feature: the phone's build of
//! this crate never sees a decoder.
//!
//! The scale is done here rather than on the phone for the same reason the
//! reading is: the watcher's dependency table is small on purpose, and a
//! bilinear resample has no business in a program whose job is to still work
//! when the system partition is the thing that broke.

mod bin;
mod scale;

#[cfg(feature = "png")]
mod read;

use anyhow::{Result, ensure};

pub use bin::{MAGIC, VERSION};

#[cfg(feature = "png")]
pub use read::from_png;

/// How many pixels wide the wordmark is drawn on a screen `screen` wide with
/// `density` dots to the inch.
///
/// The margin either side is the larger of a fifteenth of the width and 32 dp:
/// the percentage keeps a wide screen from looking like the wordmark is pinned
/// to the glass, and the 32 dp is what actually holds it off the edge on a
/// narrow one. One rule for the build and the preview, so the picture checked
/// on a desk is the picture the phone gets.
pub fn fitted_width(screen: u32, density: u32) -> u32 {
    let dp = (32.0 * f64::from(density) / 160.0).round() as u32;
    let margin = dp.max(screen * 15 / 100);
    screen.saturating_sub(margin * 2).max(1)
}

/// A picture as rows of tightly packed RGBA, the order the scanout is handed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Image {
    pub w: u32,
    pub h: u32,
    /// `w * h * 4` bytes, a row's worth at a time.
    pub rgba: Vec<u8>,
}

impl Image {
    /// A black, opaque picture of `w` by `h`.
    pub fn blank(w: u32, h: u32) -> Self {
        let mut image = Image { w, h, rgba: vec![0; (w as usize) * (h as usize) * 4] };
        for px in image.rgba.as_chunks_mut::<4>().0 {
            px[3] = 0xff;
        }
        image
    }

    /// Paint this picture onto a screen's rows, centred, over what is there.
    ///
    /// The screen is the whole panel, `sw * sh * 4` bytes: the scanout takes
    /// a frame whole, so a picture smaller than the screen has to be put in
    /// the middle of one rather than sent as a band of its own.
    pub fn draw_into(&self, screen: &mut [u8], sw: u32, sh: u32) -> Result<()> {
        let whole = (sw as usize) * (sh as usize) * 4;
        ensure!(screen.len() == whole, "a screen {sw} by {sh} is not {whole} bytes, but {}", screen.len());
        ensure!(self.w <= sw && self.h <= sh, "the picture {}x{} is larger than the screen {sw}x{sh}", self.w, self.h);
        let x = ((sw - self.w) / 2) as usize;
        let y = ((sh - self.h) / 2) as usize;
        for row in 0..self.h as usize {
            let src = &self.rgba[row * self.w as usize * 4..(row + 1) * self.w as usize * 4];
            let at = ((y + row) * sw as usize + x) * 4;
            let dst = &mut screen[at..at + src.len()];
            for (d, s) in dst.as_chunks_mut::<4>().0.iter_mut().zip(src.as_chunks::<4>().0) {
                let a = u32::from(s[3]);
                if a == 255 {
                    *d = *s;
                } else if a != 0 {
                    // Over whatever the screen already holds: a soft edge
                    // fades into the colour behind it rather than to black,
                    // so the picture reads the same on any backdrop.
                    let left = 255 - a;
                    for c in 0..3 {
                        d[c] = ((u32::from(s[c]) * a + u32::from(d[c]) * left) / 255) as u8;
                    }
                    d[3] = 0xff;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wordmark_leaves_a_margin_on_either_side() {
        assert_eq!(fitted_width(1080, 420), 756, "15% of 1080 is more than 32 dp at 420");
        assert_eq!(fitted_width(1440, 560), 1008, "and more than 32 dp at 1440 by 560");
        assert_eq!(fitted_width(300, 560), 76, "a screen narrow enough for 32 dp to win keeps that margin");
        assert_eq!(fitted_width(10, 160), 1, "a screen too narrow for any margin still gets a pixel, not a panic");
    }

    #[test]
    fn the_picture_is_put_in_the_middle_of_the_screen() {
        let mut picture = Image::blank(2, 2);
        for px in picture.rgba.as_chunks_mut::<4>().0 {
            px[0] = 0xff;
        }
        let mut screen = Image::blank(6, 4).rgba;
        picture.draw_into(&mut screen, 6, 4).unwrap();
        let at = |x: usize, y: usize| screen[(y * 6 + x) * 4..(y * 6 + x) * 4 + 4].to_vec();
        assert_eq!(at(2, 1), vec![0xff, 0, 0, 0xff], "the top-left pixel of the picture sits at x=2, y=1");
        assert_eq!(at(3, 2), vec![0xff, 0, 0, 0xff], "and its bottom-right at x=3, y=2");
        assert_eq!(at(1, 1), vec![0, 0, 0, 0xff], "nothing spills left of it");
        assert_eq!(at(4, 2), vec![0, 0, 0, 0xff], "nor right of it");
    }

    #[test]
    fn a_picture_too_large_for_the_screen_is_refused_rather_than_clipped() {
        let picture = Image::blank(7, 2);
        let mut screen = Image::blank(6, 4).rgba;
        let refused = picture.draw_into(&mut screen, 6, 4);
        assert!(refused.is_err(), "a wider picture is a build mistake, not something to crop");
    }

    #[test]
    fn a_half_there_edge_fades_into_what_is_behind_it() {
        let mut picture = Image::blank(1, 1);
        picture.rgba[..4].copy_from_slice(&[0xff, 0xff, 0xff, 128]);
        let mut screen = Image::blank(1, 1).rgba;
        picture.draw_into(&mut screen, 1, 1).unwrap();
        assert_eq!(screen[..4], [128, 128, 128, 0xff], "white at half opacity over black is grey");
    }
}
