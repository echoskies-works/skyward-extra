//! The startup screen: the wordmark, on black, while the system comes up.
//!
//! The picture is the build's, not this program's. `skyward-pack` reads a PNG,
//! scales it to this phone's width and writes it as rows of RGBA; what is
//! left here is to put it in the middle of the panel and let the panel go
//! before the system opens it. That is why `skyward-logo`'s PNG reading is a
//! feature left off in this build: a decoder has no business in the program
//! whose whole job is to still be there when the system is not.

use crate::screen::Screen;
use anyhow::{Context, Result};
use skyward_logo::Image;

/// The picture the ramdisk carries, where the packer put it.
pub fn read() -> Result<Image> {
    let at = skyward_sys::STARTUP_LOGO;
    let bytes = std::fs::read(at).with_context(|| format!("read {at}"))?;
    Image::decode(&bytes).with_context(|| format!("read the picture in {at}"))
}

/// A black screen of `w` by `h` with the picture in the middle of it.
///
/// A picture larger than the screen is a build mistake, and one the phone
/// should not refuse to start over: the panel keeps the black it began with
/// and the system still comes up. That is why this says so nowhere.
pub fn render(w: u32, h: u32, picture: &Image) -> Screen {
    let mut screen = Screen::new(w, h);
    let _ = picture.draw_into(&mut screen.data, w, h);
    screen
}

/// Show the startup screen, and let the panel go before anything else takes it.
///
/// The frame is the whole panel: the scanout takes one whole, so the picture
/// goes into the middle of a black one. Letting the surface go is the point of
/// this being one function — the child this process forks opens the panel
/// again to become the system, and a scanout still held here would keep it
/// from getting the master.
#[cfg(target_os = "android")]
pub fn show() -> Result<()> {
    use crate::CARD;
    use skyward_kms::KmsSurface;

    let picture = read()?;
    let mut surface = KmsSurface::open(CARD).context("open the panel for the startup screen")?;
    let (w, h) = surface.size();
    let screen = render(w, h, &picture);
    surface.present_frame(&screen.data, w, h).context("put the startup screen up")?;
    drop(surface);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_picture_sits_in_the_middle_of_a_black_screen() {
        let mut picture = Image::blank(2, 2);
        for px in picture.rgba.as_chunks_mut::<4>().0 {
            px[0] = 0xff;
        }
        let screen = render(8, 6, &picture);
        assert_eq!((screen.w, screen.h), (8, 6));
        let at = |x: usize, y: usize| screen.data[(y * 8 + x) * 4..(y * 8 + x) * 4 + 4].to_vec();
        assert_eq!(at(3, 2), vec![0xff, 0, 0, 0xff], "the picture starts at x=3, y=2");
        assert_eq!(at(0, 0), vec![0, 0, 0, 0xff], "and everything around it is black");
    }
}
