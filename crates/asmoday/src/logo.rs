//! The startup screen: the wordmark on black, with the build's name and the
//! slot it booted on printed at the top, while the system comes up.
//!
//! The picture is the build's, not this program's. `skyward-pack` reads a PNG,
//! scales it to this phone's width and writes it as rows of RGBA; what is
//! left here is to put it in the middle of the panel and let the panel go
//! before the system opens it. That is why `skyward-logo`'s PNG reading is a
//! feature left off in this build: a decoder has no business in the program
//! whose whole job is to still be there when the system is not.

use crate::screen::{LINE_H, LIT, Screen};
use anyhow::{Context, Result};
use skyward_logo::Image;

/// The picture the ramdisk carries, where the packer put it.
pub fn read() -> Result<Image> {
    let at = skyward_sys::STARTUP_LOGO;
    let bytes = std::fs::read(at).with_context(|| format!("read {at}"))?;
    Image::decode(&bytes).with_context(|| format!("read the picture in {at}"))
}

/// The lines the startup screen prints above the wordmark.
///
/// The build's name and the Skyward release it sits on come first, always.
/// The slot sits on the next line when the bootloader named one; any line
/// after it follows the same rule, so a missing line leaves no gap.
pub(crate) fn banner(slot: Option<&str>) -> Vec<String> {
    let mut lines = vec![format!(
        "Skyward-Extra v{} (BasedSkyward v{})",
        skyward_sys::brand::SWEX_VERSION,
        skyward_sys::brand::SKYWARD_VERSION
    )];
    if let Some(slot) = slot {
        lines.push(format!("[slot {slot}]"));
    }
    lines
}

/// A black screen of `w` by `h` with the picture in the middle of it and
/// [`banner`] printed from the top-left corner.
///
/// A picture larger than the screen is a build mistake, and one the phone
/// should not refuse to start over: the panel keeps the black it began with
/// and the system still comes up. That is why this says so nowhere.
pub fn render(w: u32, h: u32, picture: &Image, slot: Option<&str>) -> Screen {
    let mut screen = Screen::new(w, h);
    let _ = picture.draw_into(&mut screen.data, w, h);
    let mut y = crate::paint::top(h);
    for line in banner(slot) {
        screen.draw_left(y, &line, LIT);
        y += LINE_H as i32;
    }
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
    let screen = render(w, h, &picture, crate::bootstate::slot_suffix());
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
        let screen = render(8, 6, &picture, None);
        assert_eq!((screen.w, screen.h), (8, 6));
        let at = |x: usize, y: usize| screen.data[(y * 8 + x) * 4..(y * 8 + x) * 4 + 4].to_vec();
        assert_eq!(at(3, 2), vec![0xff, 0, 0, 0xff], "the picture starts at x=3, y=2");
        assert_eq!(at(0, 0), vec![0, 0, 0, 0xff], "and everything around it is black");
    }

    #[test]
    fn the_banner_names_both_versions_and_the_slot() {
        let lines = banner(Some("_a"));
        assert_eq!(
            lines[0],
            format!("Skyward-Extra v{} (BasedSkyward v{})", skyward_sys::brand::SWEX_VERSION, skyward_sys::brand::SKYWARD_VERSION)
        );
        assert_eq!(lines[1], "[slot _a]");
        assert_eq!(banner(None), vec![lines[0].clone()], "with no slot the line is left out, not blanked");
    }

    #[test]
    fn the_banner_sits_at_the_top_and_the_slot_follows_it_by_one_line() {
        let blank = Image::blank(1, 1);
        let has_lit = |screen: &Screen, y0: u32, y1: u32| {
            (y0..y1).any(|y| {
                (0..screen.w).any(|x| {
                    let at = ((y * screen.w + x) * 4) as usize;
                    screen.data[at..at + 3] == [0xff, 0xff, 0xff]
                })
            })
        };
        let top = crate::paint::top(400) as u32;
        let with_slot = render(1080, 400, &blank, Some("_a"));
        assert!(has_lit(&with_slot, top, top + 48), "the version line opens the screen");
        assert!(has_lit(&with_slot, top + LINE_H, top + LINE_H + 48), "the slot line comes right under it");
        let without_slot = render(1080, 400, &blank, None);
        assert!(has_lit(&without_slot, top, top + 48), "the version line opens the screen");
        assert!(!has_lit(&without_slot, top + LINE_H, top + LINE_H + 48), "no slot leaves no line behind");
    }
}
