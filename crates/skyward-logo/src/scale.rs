//! A picture at another size, for a screen whose width the build knows.
//!
//! Bilinear and nothing cleverer: the source is a wordmark with soft edges,
//! and a nearest-neighbour shrink would leave it steppier than the panel it
//! is put on. Lanczos would be sharper still, and would also ring around the
//! strokes — the thing a boot screen's type is least able to hide.

use super::Image;

impl Image {
    /// This picture `width` wide, its height following its own ratio.
    ///
    /// The height is rounded to the nearest row rather than cut down, so a
    /// picture comes out the same size whichever way it is asked for.
    pub fn scaled_to_width(&self, width: u32) -> Image {
        let width = width.max(1);
        if self.w == 0 || self.h == 0 {
            return Image::blank(width, 1);
        }
        let height = ((u64::from(self.h) * u64::from(width) + u64::from(self.w) / 2) / u64::from(self.w)).max(1) as u32;
        let mut out = Image { w: width, h: height, rgba: vec![0; (width as usize) * (height as usize) * 4] };

        let step_x = self.w as f32 / width as f32;
        let step_y = self.h as f32 / height as f32;
        let last_x = (self.w - 1) as f32;
        let last_y = (self.h - 1) as f32;
        let mut at = 0;
        for y in 0..height {
            // Where the middle of this row lands in the source, held inside
            // it: the halves at either edge would otherwise lean on rows
            // that are not there.
            let fy = ((y as f32 + 0.5) * step_y - 0.5).clamp(0.0, last_y);
            let y0 = fy.floor() as u32;
            let y1 = (y0 + 1).min(self.h - 1);
            let wy = fy - y0 as f32;
            for x in 0..width {
                let fx = ((x as f32 + 0.5) * step_x - 0.5).clamp(0.0, last_x);
                let x0 = fx.floor() as u32;
                let x1 = (x0 + 1).min(self.w - 1);
                let wx = fx - x0 as f32;
                for c in 0..4 {
                    let top = self.sample(x0, y0, c) * (1.0 - wx) + self.sample(x1, y0, c) * wx;
                    let bottom = self.sample(x0, y1, c) * (1.0 - wx) + self.sample(x1, y1, c) * wx;
                    out.rgba[at + c] = (top * (1.0 - wy) + bottom * wy).round().clamp(0.0, 255.0) as u8;
                }
                at += 4;
            }
        }
        out
    }

    fn sample(&self, x: u32, y: u32, c: usize) -> f32 {
        f32::from(self.rgba[(y as usize * self.w as usize + x as usize) * 4 + c])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_height_follows_the_ratio() {
        let picture = Image::blank(1260, 194);
        let scaled = picture.scaled_to_width(756);
        assert_eq!(scaled.w, 756);
        assert_eq!(scaled.h, 116, "194 * 756 / 1260 rounds to 116");
        assert_eq!(scaled.rgba.len(), 756 * 116 * 4);
    }

    #[test]
    fn a_row_between_two_others_comes_out_between_them() {
        // Three rows tall and one wide: white, black, white. Asked for twice
        // the width it becomes six rows tall, and the rows that fall between
        // two of the source's are the two of them mixed, not one of them
        // picked.
        let mut picture = Image::blank(1, 3);
        for row in [0usize, 2] {
            picture.rgba[row * 4..row * 4 + 4].copy_from_slice(&[0xff, 0xff, 0xff, 0xff]);
        }
        let tall = picture.scaled_to_width(2);
        assert_eq!((tall.w, tall.h), (2, 6));
        let grey = |row: usize| tall.rgba[row * 2 * 4];
        assert_eq!(grey(0), 0xff, "the first row is the white it started as");
        assert_eq!(grey(5), 0xff, "and so is the last");
        // Six rows from three: the two below the top one lean white, the two
        // above the bottom one lean black. None of them is either source row
        // picked whole — that is the whole point of asking for a blend.
        assert!(grey(1) < 0xff && grey(1) > 0x00, "the row under the top one is between, but {}", grey(1));
        assert!(grey(2) < grey(1), "as it nears the black row it darkens");
        assert!(grey(2) > 0x00, "but it is not yet black, because no sample lands on it");
    }

    #[test]
    fn a_single_pixel_picture_becomes_a_solid_block() {
        let mut picture = Image::blank(1, 1);
        picture.rgba[..4].copy_from_slice(&[0x10, 0x20, 0x30, 0xff]);
        let scaled = picture.scaled_to_width(5);
        assert_eq!((scaled.w, scaled.h), (5, 5), "a square stays square");
        for px in scaled.rgba.as_chunks::<4>().0 {
            assert_eq!(px, &[0x10, 0x20, 0x30, 0xff]);
        }
    }
}
