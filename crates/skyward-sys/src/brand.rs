//! Names this recovery gives itself rather than taking from Cargo.
//!
//! The Skyward release the build sits on comes from `CARGO_PKG_VERSION`,
//! which every crate in the workspace inherits from one field. This
//! extension's own version has no such field: it moves on its own schedule,
//! and more than one side reads it — the pages that show it and the watcher
//! that prints it on the startup screen — so it lives here, in the one crate
//! both sides already depend on.

/// The Skyward release this build sits on, inherited from the workspace's
/// one version field: every crate in the build expands to the same value.
pub const SKYWARD_VERSION: &str = env!("CARGO_PKG_VERSION");

/// This extension's own version. It moves on its own schedule: the Skyward
/// release tracks the upstream version it was last brought up to, which is
/// a different clock.
pub const SWEX_VERSION: &str = "0.1.7";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_versions_have_three_numbers() {
        for version in [SKYWARD_VERSION, SWEX_VERSION] {
            let parts: Vec<&str> = version.split('.').collect();
            assert_eq!(parts.len(), 3, "a version reads major.minor.patch, got {version}");
            assert!(parts.iter().all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())), "every part is a number, got {version}");
        }
    }
}
