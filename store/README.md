# Saber for the Microsoft Store

The Store edition is an x64 Windows desktop MSIX. The portable [GitHub download](https://github.com/oshoubber/Saber/releases/latest) stays free. Both editions have the same editing tools. The Store edition uses the installed media engines and leaves updates to Microsoft. The portable edition extracts its engines and uses its own updater.

[Listing and certification notes](listing.md) · [Privacy policy](PRIVACY.md)

## Build and inspect

Use PowerShell 7.4+, x64 MSVC Rust, Visual Studio C++ tools, the Windows SDK (MakePri and MakeAppx) and 7-Zip. Run from the repository root.

```powershell
./store/pack.ps1 -LocalTest
./store/screenshots.ps1
```

The packer verifies formatting, Clippy, tests, third-party notices, engine hashes and package contents. It extracts the unsigned MSIX, compares payload hashes and runs the extracted executable with `--verify-runtime`. This loads libmpv without showing the editor. Add `-Offline` when the Cargo dependencies and engines are already cached. Use `./package.ps1 -PrepareEngines` to populate the engine cache separately.

The screenshot script builds a separate QA executable, generates a silent sample recording, captures five offscreen frames and exports an eight-second selection. It checks for changes to the input and decodes the exported file. The QA feature is only for testing. Run the scripts sequentially because they reuse the Store build directory.

- `dist/store/local-test/` holds a test package with a placeholder identity. Never upload it.
- `dist/store/screenshots/` holds the desktop PNGs in listing order, starting with the welcome screen.
- `target/` holds temporary builds, unpacked packages, sample recordings and verification files. All generated files stay outside Git.

## Private submission

1. Reserve **Saber - Video Trimmer** under Almantix as an MSIX app. Open Product identity. Verify the publisher CN in [AppxManifest.xml](AppxManifest.xml) against the dashboard. Copy the exact **Package/Identity/Name** value, distinct from the product ID and display name.
2. Run `./store/pack.ps1 -Identity (Read-Host 'Package/Identity/Name')`. Use the unsigned package, SHA-256 file and 300 px tile in `dist/store/`. Cargo 0.2.2 maps to MSIX 1.2.2.0 by adding one to the major version and reserving the last component for Microsoft.
3. Check the [public privacy URL](https://github.com/oshoubber/Saber/blob/main/store/PRIVACY.md) while signed out. Use the English (US) listing and the desktop screenshots. Review the USD 2.99 one-time price, local file access disclosure, supported markets and age ratings. Choose manual publication and save the draft.
4. Before certification, complete the distribution review below. Test a signed or Store-delivered installation on a clean x64 PC. Verify Start, Explorer **Open with**, offline playback, preview, audio, export, Settings, notices and uninstall. Check the Microsoft Store manages updates. Leave certification and publishing to the publisher.

## Distribution review

The included Gyan FFmpeg 9.1 Essentials README identifies GPLv3 and revision `74e4393595`. Saber runs FFmpeg as a child process and loads libmpv directly into the editor. The pinned libmpv archive identifies revision `afd386480c`. [mpv’s licensing notes](https://github.com/mpv-player/mpv/blob/master/Copyright) describe different build configurations. Confirm the license and build flags for this exact DLL and its linked components before deciding on redistribution terms for Saber.

The package includes the upstream license texts, build notes and [source references](../assets/SOURCE.txt). Verify access to complete matching source, dependencies, patches and build scripts for the distributed binaries, including continued availability and clear download instructions. Review the bundled GPL terms, [FFmpeg guidance](https://ffmpeg.org/legal.html), applicable codec rights and compatibility with the intended Store terms. These checks also matter for the portable release. The automated checks only verify file integrity and notice coverage.
