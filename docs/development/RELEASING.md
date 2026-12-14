# Releasing and auto-update

Ninja Code checks for updates at launch (production builds only) and from the status bar
("Check for updates"). When a newer signed version exists it shows a "What's new in X" dialog
with the release notes, then downloads, verifies the signature, installs and relaunches.

## How it works

- `src/features/updater/useUpdater.ts` wraps `@tauri-apps/plugin-updater`: `check(manual)`,
  `install()` (progress, then `relaunch()`), `dismiss()` ("Later"). A launch check is silent
  on failure; a manual check shows "Couldn't check for updates".
- `src/features/updater/UpdateDialog.tsx` shows the version and notes (`notes.ts` renders the
  light Markdown as plain text, never HTML).
- Rust registers `tauri-plugin-updater` (desktop only) and `tauri-plugin-process`; capabilities
  grant `updater:default` and `process:allow-restart`.
- `src-tauri/tauri.conf.json` holds the updater endpoint
  (`https://github.com/u-ninja/project_ide/releases/latest/download/latest.json`) and the public
  key. `src-tauri/tauri.release.conf.json` (used only by the release workflow) turns on signed
  updater artifacts and ad-hoc macOS signing, so a normal `pnpm tauri build` needs no secret key.
- `.github/workflows/release.yml` runs on a `v*` tag: checks the tag equals the app version,
  extracts the version's section of `CHANGELOG.md` (`scripts/release-notes.mjs`), runs the tests,
  builds macOS arm64 and Intel with `tauri-apps/tauri-action@v1`, and publishes a GitHub Release
  with signed bundles and `latest.json`. The release body is the changelog section, which is what
  users see in "What's new".

## One-time setup (maintainer)

1. Generate the signing key pair, protected with a password you keep:
   `pnpm tauri signer generate -w ~/.tauri/ninja-code.key`
2. Put the **public** key (`~/.tauri/ninja-code.key.pub`) into `plugins.updater.pubkey` in
   `src-tauri/tauri.conf.json` (it currently holds a placeholder, so updates cannot verify yet).
3. Add repository secrets `TAURI_SIGNING_PRIVATE_KEY` (the private key file's content) and
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Back the private key up: if it is lost, installed
   copies can never be updated. Never commit it.
4. In the repo's Settings > Actions > General, allow workflows read and write permissions.

## Shipping a version

1. Bump the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`.
2. Move the `[Unreleased]` entries of `CHANGELOG.md` under a new `## [X.Y.Z] - date` heading,
   written for users.
3. Commit, then `git tag vX.Y.Z && git push --tags`.

## Status of what is verified

- Unit tests cover the update state machine, the dialog, the notes parser and the changelog
  extraction (`pnpm test`).
- Verified end to end on this machine with a throwaway test key and a local manifest: an
  installed 0.1.0 build fetched the manifest for 0.1.1 and showed the What's new dialog with the
  notes, and the signed bundle built with the release overlay.
- **Not yet verified:** the actual install-and-relaunch click, rejection of a tampered bundle, and
  the GitHub Actions workflow (it has never run). The production key and public key are not set up.
- macOS: the update signature is separate from Apple code signing. Builds use an ad-hoc identity
  (no Apple Developer ID or notarization), so a first install from a download shows a Gatekeeper
  warning. Notarization is a separate maintainer decision.
- Only macOS targets are built by the workflow.
