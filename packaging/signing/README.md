# Velor Release Signing

- Authenticode: sign `velor.exe`, `velor-settings.exe`, `velor-watchdog.exe`, `velor-updater.exe`, and installer `.exe` in CI.
- Ed25519: sign `manifest.json` with the release private key; embed only the public key in `crates/updater`.
