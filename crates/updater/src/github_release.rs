use config::UpdateChannel;
use serde::{Deserialize, Serialize};
use std::path::Path;

use crate::channels::is_newer_version;
use crate::manifest::ReleaseManifest;
use crate::verify_ed25519::verify_manifest_signature;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubAsset {
    pub name: String,
    pub browser_download_url: String,
    pub size: u64,
    #[serde(default)]
    pub digest: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GitHubRelease {
    pub tag_name: String,
    pub html_url: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub assets: Vec<GitHubAsset>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckResult {
    UpToDate {
        current: String,
    },
    Available {
        version: String,
        html_url: String,
        notes: String,
        manifest_url: Option<String>,
        signature_url: Option<String>,
        zip_url: Option<String>,
        zip_sha256: Option<String>,
        installer_url: Option<String>,
        installer_sha256: Option<String>,
    },
}

pub fn parse_github_release(
    json: &str,
    current_version: &str,
    channel: UpdateChannel,
) -> Result<UpdateCheckResult, String> {
    let release: GitHubRelease = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let candidate = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_owned();
    if release.prerelease && channel == UpdateChannel::Stable {
        return Ok(UpdateCheckResult::UpToDate {
            current: current_version.to_owned(),
        });
    }
    if !is_newer_version(current_version, &candidate, channel) {
        return Ok(UpdateCheckResult::UpToDate {
            current: current_version.to_owned(),
        });
    }
    let find_asset = |pred: &dyn Fn(&str) -> bool| {
        release
            .assets
            .iter()
            .find(|a| pred(&a.name.to_lowercase()))
            .map(|a| a.browser_download_url.clone())
    };
    let zip_asset = release.assets.iter().find(|a| {
        let n = a.name.to_lowercase();
        n.starts_with("velor-v") && n.ends_with(".zip")
    });
    let zip_sha256 = zip_asset
        .and_then(|a| a.digest.as_deref())
        .and_then(|d| d.strip_prefix("sha256:"))
        .map(str::to_owned);
    let installer = release.assets.iter().find(|a| {
        let n = a.name.to_lowercase();
        n.starts_with("velor-setup") && n.ends_with(".exe")
    });
    let installer_url = installer.map(|a| a.browser_download_url.clone());
    let installer_sha256 = installer
        .and_then(|a| a.digest.as_deref())
        .and_then(|d| d.strip_prefix("sha256:"))
        .map(str::to_owned);
    Ok(UpdateCheckResult::Available {
        version: candidate,
        html_url: release.html_url,
        notes: release.body,
        manifest_url: find_asset(&|n| n == "manifest.json"),
        signature_url: find_asset(&|n| n == "manifest.sig"),
        zip_url: zip_asset
            .map(|a| a.browser_download_url.clone())
            .or_else(|| find_asset(&|n| n.ends_with(".zip"))),
        zip_sha256,
        installer_url,
        installer_sha256,
    })
}

pub fn verify_staged_release(
    manifest_bytes: &[u8],
    sig_hex: &str,
    pubkey_hex: &str,
    staged_dir: &Path,
) -> Result<ReleaseManifest, String> {
    verify_manifest_signature(manifest_bytes, sig_hex, pubkey_hex).map_err(|e| e.to_string())?;
    let raw = std::str::from_utf8(manifest_bytes).map_err(|e| e.to_string())?;
    let manifest = ReleaseManifest::from_json(raw).map_err(|e| e.to_string())?;
    for entry in &manifest.files {
        let disk_path = staged_dir.join(&entry.relative_path);
        manifest
            .verify_file(entry, &disk_path)
            .map_err(|e| e.to_string())?;
    }
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::{ReleaseFileEntry, compute_sha256_hex};
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn parses_newer_same_and_prerelease_github_json() {
        let sample = r#"{
            "tag_name": "v0.2.0",
            "html_url": "https://github.com/velor-shell/velor/releases/tag/v0.2.0",
            "body": "Notes",
            "prerelease": false,
            "assets": [
                {"name": "manifest.json", "browser_download_url": "https://example.com/manifest.json", "size": 100},
                {"name": "manifest.sig", "browser_download_url": "https://example.com/manifest.sig", "size": 128},
                {"name": "velor-v0.2.0-windows-x64.zip", "browser_download_url": "https://example.com/velor.zip", "size": 999}
            ]
        }"#;
        let res = parse_github_release(sample, "0.1.0", UpdateChannel::Stable).expect("parse");
        match res {
            UpdateCheckResult::Available {
                version,
                manifest_url,
                signature_url,
                zip_url,
                ..
            } => {
                assert_eq!(version, "0.2.0");
                assert!(manifest_url.is_some());
                assert!(signature_url.is_some());
                assert!(zip_url.is_some());
            }
            UpdateCheckResult::UpToDate { .. } => panic!("expected available"),
        }
        assert!(matches!(
            parse_github_release(sample, "0.2.0", UpdateChannel::Stable).expect("parse"),
            UpdateCheckResult::UpToDate { .. }
        ));

        let pre = sample
            .replace("\"v0.2.0\"", "\"v0.2.0-beta.1\"")
            .replace("false", "true");
        assert!(matches!(
            parse_github_release(&pre, "0.1.0", UpdateChannel::Stable).expect("parse"),
            UpdateCheckResult::UpToDate { .. }
        ));
    }

    #[test]
    fn verifies_signed_staged_release_and_hashes() {
        let dir = std::env::temp_dir().join(format!("velor_upd_stage_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let bin = dir.join("velor.exe");
        std::fs::write(&bin, b"velor-binary-bytes").expect("write bin");
        let hash = compute_sha256_hex(&bin).expect("hash");

        let manifest = ReleaseManifest {
            schema_version: 1,
            version: "0.2.0".to_owned(),
            channel: "stable".to_owned(),
            files: vec![ReleaseFileEntry {
                relative_path: "velor.exe".to_owned(),
                sha256_hex: hash,
                size_bytes: 18,
            }],
        };
        let bytes = serde_json::to_vec(&manifest).expect("json");
        let signing = SigningKey::from_bytes(&[9_u8; 32]);
        let sig_hex = hex::encode(signing.sign(&bytes).to_bytes());
        let pk_hex = hex::encode(signing.verifying_key().to_bytes());

        assert!(verify_staged_release(&bytes, &sig_hex, &pk_hex, &dir).is_ok());
        std::fs::write(&bin, b"corrupted").expect("tamper");
        assert!(verify_staged_release(&bytes, &sig_hex, &pk_hex, &dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
