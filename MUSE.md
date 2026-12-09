# Muse Installer

Installs **Muse for iPhone** from a Windows PC and sets up its on-device auto-refresh.

A fork of [iloader](https://github.com/nab138/iloader) by nab138 (MIT, see `LICENSE`;
the iloader name and logo are not used, see `LICENSE-BRANDING`). Not affiliated with
or endorsed by iloader.

What it adds:
- **Install Muse**: downloads the latest `Muse.ipa` from usemuse.space, signs it with
  your Apple ID and installs it, then puts the pairing file in Muse's Documents
  (`MusePairing.plist`). Muse then renews its own 7-day signature on the phone
  (Settings → Auto-refresh, needs LocalDevVPN), no PC needed after this.
- **Apple driver**: if Apple Mobile Device Support is missing, installs Apple's own MSI
  (SHA-256 checked) — no iTunes needed.
- iloader's SideStore / IPA installers stay under "Advanced".

Build: `npm install` then `npx tauri build` →
`src-tauri/target/release/bundle/nsis/Muse Installer_<v>_x64-setup.exe`.
