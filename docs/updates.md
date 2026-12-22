# Saber updates

The stable Windows x64 app checks the GitHub Releases API for oshoubber/Saber. The last successful check, opt-out and offered version live in %LOCALAPPDATA%\Saber\updates.json. Settings and media stay outside the EXE. A manual check works even with scheduling off. There is no unattended restart.

The updater tries GitHub without credentials first. For private releases it can use the existing GitHub login in Git Credential Manager under C:\Program Files\Git. It never prompts or saves the token. Authentication is sent only to api.github.com. Without access, sign in to Git for Windows with a permitted account or download Saber.exe from Releases while signed in.

Saber stages a verified replacement and the previous EXE in a temporary directory beside the application. Keep that directory until the new app opens. If launch fails the helper restores the previous file. If interrupted, close all copies, preserve the recovery folder, and restore previous.exe from Saber.exe.saber-update to the original path or download Saber.exe again. Keep the name you used for your shortcut. Older builds without an updater require one manual replacement.

## Publishing

1. Bump the stable version in Cargo.toml, run cargo check and commit Cargo.lock. Add docs/releases/vX.Y.Z.md for the release notes.
2. Push to main. The release workflow builds only a newer stable version. A manual workflow run on main can retry a failed build. The Windows job tests and packages once, then checks the actual EXE's embedded runtime. Its artifact feeds the separate publish job. No credentials are needed to run local tests.
3. The signing step derives the public half of SABER_UPDATE_KEY and requires a byte-for-byte match with assets/update.pub. It signs the exact update.json bytes. Publication rechecks main, stable versions and tag availability. The manual download is Saber.exe. The other files are a SHA-256 checksum and signed metadata for the updater.

Keep SABER_UPDATE_KEY only in the private repository's Actions secrets. It is an app-specific Ed25519 PKCS#8 key in base64. The one-time bootstrap script requires an authenticated GitHub CLI and refuses an existing secret or pin. Never replace one side of a deployed key pair. Plan rotation with a bridge release trusted by the old key before introducing a new pin. If the signing secret is lost, existing clients require an independently verified manual upgrade.

Run node scripts/test-signing.mjs for isolated signing tests. Run cargo test --release --locked and ./qa/smoke.ps1 after ./package.ps1 for Windows checks. The optional network check uses cargo test --release live_release_check -- --ignored --nocapture.
