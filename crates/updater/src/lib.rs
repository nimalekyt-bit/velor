#![forbid(unsafe_code)]

pub mod channels;
pub mod download;
pub mod github_release;
pub mod manifest;
pub mod rollback;
pub mod verify_ed25519;

pub use channels::is_newer_version;
pub use manifest::{ReleaseFileEntry, ReleaseManifest};
pub use rollback::{atomic_swap_with_backup, rollback_from_backup};
pub use verify_ed25519::verify_manifest_signature;
