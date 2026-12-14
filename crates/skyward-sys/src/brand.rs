//! Names this recovery gives itself rather than taking from Cargo.
//!
//! The Skyward release the build sits on comes from `CARGO_PKG_VERSION`,
//! which every crate in the workspace inherits from one field. This
//! extension's own version has no such field: it moves on its own schedule,
//! and more than one side reads it — the pages that show it and the watcher
//! that prints it on the startup screen — so it lives here, in the one crate
//! both sides already depend on.

/// This extension's own version. It moves on its own schedule: the Skyward
/// release tracks the upstream version it was last brought up to, which is
/// a different clock.
pub const SWEX_VERSION: &str = "0.1.7";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_has_three_numbers() {
        let parts: Vec<&str> = SWEX_VERSION.split('.').collect();
        assert_eq!(parts.len(), 3, "a version reads major.minor.patch, got {SWEX_VERSION}");
        assert!(parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())), "every part is a number, got {SWEX_VERSION}");
    }
}
