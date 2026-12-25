# Saber

[Download Saber.exe for Windows x64](https://github.com/oshoubber/Saber/releases/latest/download/Saber.exe) and run it from any writable folder. You only need this one file. Drop a recording onto the window or use Explorer’s **Open with** to choose Saber. Your videos stay on your PC.

The GitHub download is free. See the [Microsoft Store build guide](store/README.md) and [privacy policy](store/PRIVACY.md) for details about the two editions.

## Make a clip

1. Click the glass stack, press Ctrl+O or drop a recording into Saber.
2. Press Space to play. Tap C at the start of the part you want to keep. Tap C again at its end. A third tap begins another selection. Press P to preview the selection.
3. Press E to review the lossless cut, then Enter to save. Ctrl+E exports immediately with the current choices.
4. Look next to the original or choose Change in the export dialog. A new file is created for each export. Show file opens Explorer. Existing names get a numbered suffix.

| Keys | Action |
| --- | --- |
| Space, M, F | Toggle playback, mute preview, fullscreen |
| Comma and period | Step backward or forward by one frame |
| Left and right arrows | Seek 5 seconds, or 1 second with Shift |
| Home and End | Seek to the beginning or end |
| C | Mark start, then end |
| I and O | Set a specific edge at the playhead |
| [ and ] | Jump to the start or end mark |
| P | Play the selection |
| Ctrl+Z and R | Undo a trim or reset the selection |
| E and Ctrl+E | Export options or quick export |
| F1, Ctrl+comma, Escape | Shortcuts, settings, dismiss |

Click the filmstrip to seek or drag its two handles. The end mark is exclusive. Use the export audio switch to remove sound from a file. M affects playback only.

Open another video with the folder button, Ctrl+O or a drop. The glass stack lights up as the next video opens. Saber keeps the current clip paused and preserves your trim until the new picture is ready. Press Escape during loading to cancel. If a file fails to open, you can keep editing the previous clip.

During a drag, Saber uses smaller preview frames until you pause or release. It builds these in memory alongside the filmstrip, with up to 96 MiB of RGB samples per clip. Long or demanding recordings and sections still loading use direct seeks. Preview resolution and sampling never change the source, the marked times or the export settings.

## Glass and notices

Open Settings with **Ctrl+,** and drag **Glass finish**. Clear keeps the scene behind the glass sharp. Moving toward Matte progressively blurs the video or interface underneath while the controls stay sharp. The setting also applies to the glass stack and is saved when you release the slider.

**Third-party notices** opens the bundled notices in your default text editor, even offline.

## Export clip

Press **E** to review the output and **Enter** to export. **Ctrl+E** uses the current clip’s options immediately. Every newly opened video starts at 100% with its audio included when available.

* **Lossless cut** copies the original streams at full resolution. The start may move back to an earlier keyframe. For precise cuts, especially before sharing sensitive footage, choose H.264 or FFV1 under **… → More options**.
* **Resolution** scales both dimensions from 25% to 100%. Drag the thumb, click a percentage under the track, or click the number to enter an exact percentage. Enter confirms the number. A focused thumb supports arrows, Home and End. H.264 dimensions round to even pixels. A percentage describes width and height, so 50% produces one quarter of the source pixel count. File size depends on the content.
* **Resize & encode** produces a frame-accurate H.264 MP4 with AAC when audio is enabled. Saber tries NVIDIA, Intel and AMD encoders before falling back to the CPU. In Automatic mode, returning to Original restores stream copy.
* **Include audio** affects the exported file independently of preview mute. If the source has no audio the row explains why.

### More options

* Turn off **Include video** to extract the audio. Choose Copy, AAC or lossless FLAC.
* **Automatic** follows the scale. **H.264** also allows an exact cut at 100%. **FFV1** restores original resolution and creates a lossless MKV archive with FLAC when audio is included. This can produce large files. Scaling down switches FFV1 back to Automatic.
* A frame rate cap or file size limit selects H.264. For a silent display clip, turn off audio, choose a suitable resolution and cap the frame rate at 30 fps for H.264 Main. For sharing, the 10, 25 and 50 MB limits adjust bitrate and use stereo AAC when audio is enabled. Oversized results are rejected. Return to Automatic to clear both limits.
* Exports use the selected video and audio streams. Other tracks, subtitles, chapters and embedded artwork are omitted by default. Compatible MP4 or MOV exports can keep detected cover art. Explorer may still generate a preview.

The cog opens Settings. Changes to Clear–Matte and Reduce motion are stored under %LOCALAPPDATA%\Saber. In the portable edition, Settings → About Saber checks for stable releases daily. You can opt out or check manually. Click the update arrow to download, verify, and restart with your clip and trim restored. Close other windows of the same copy first. Private releases require repository access through an existing Git Credential Manager sign-in with Git for Windows. Editing works offline.

**Coming from 0.1.0?** Download Saber.exe once and replace the old copy after closing it. The program verifies and caches the bundled media engines in %LOCALAPPDATA%\Saber\runtime. The first launch unpacks about 234 MB into that cache. Subsequent launches reuse the verified files. The EXE works offline without an installer, engine downloads or an external copy of 7-Zip. See [update and recovery instructions](docs/updates.md).

## Build from source

Use a current stable x64 MSVC Rust toolchain, Visual Studio C++ Build Tools with Windows SDK, PowerShell 7 and 7-Zip. Open PowerShell at the project root.

```powershell
./package.ps1
cargo fmt --all -- --check
cargo clippy --release --workspace --all-features --all-targets --locked -- -D warnings
cargo test --release --workspace --locked
cargo audit --deny unmaintained
```

The first package step downloads the pinned media builds if absent and verifies SHA-256 values. It compresses FFmpeg 9.1 Essentials and libmpv together with the x86 BCJ filter and XZ. Later builds reuse the verified binaries and compressed stream. When changing an engine, update its hash and exact byte count in src/runtime.rs, the corresponding pins in package.ps1 and the upstream details in assets/SOURCE.txt. Test first launch with a fresh LOCALAPPDATA directory. Install cargo-audit separately for the final command. Run dist\Saber.exe. Use the packaged EXE. The raw Cargo target has no embedded media files.

Two overlapping bands of light sweep in from each side, inspired by [React Bits Light Rays](https://www.reactbits.dev/c/backgrounds/light-rays). The glass plates stay extended. A soft aura moves around them while you hover over the stack or drag a file over the window. Click the stack to press the plates together and open the video picker. Turn on **Reduce motion** in Settings to keep the stack and lights still. Saber also respects the Windows animation setting.

The native egui/Glow application uses the same graphics context for Liquid Glass and libmpv. The application owns selections, shortcuts, preferences and the export worker. FFmpeg handles thumbnail sampling and encoding. The playsurface uses a registered GPU texture, and the media player handles audio timing. No web runtime is used.

| Area | Source |
| --- | --- |
| Main window and timeline | src/studio.rs, src/studio/editor.rs |
| Export, settings and shortcuts | src/studio/panels.rs |
| Trim rules, formats, worker and safe output creation | src/clip.rs, src/media.rs |
| libmpv client and OpenGL interop | src/player.rs |
| Isometric glass, side lights and refraction | src/glass.glsl, src/glass.rs |
| Windows caption, pointer filtering and icon | src/shell.rs, src/shell/pointer.rs, art.rs |

The vendored desktop-buttons crate is the local design library snapshot with an enlarged slider hit area. The Windows AccessKit adapter and its upgrade check are documented in vendor/accesskit_winit. Settings opens notices.txt. The media engine cache also contains SOURCE.txt, LICENSE, mpv-copyright.txt and mpv-gpl.txt. The updater verifies a detached Ed25519 signature on release metadata. Windows Authenticode signing is separate. Review source distribution and licensing obligations before redistribution.

The optional qa feature runs a synthetic file drop and drag sequence on an offscreen window. Build without this feature for regular use. See qa for test scripts.
