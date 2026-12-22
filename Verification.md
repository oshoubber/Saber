# Saber 0.2.0 single-file release checks

- Start with only Saber.exe in a writable folder. Verify engine extraction in a fresh user profile with the --verify-runtime flag.
- The standalone export test at 125% scaling preserved video and audio packets, matched decoded frames 151–300, and produced muted 320×180 H.264 and AAC-only exports.
- A disposable 0.1.99 build with a separate test key restored the original EXE after a failed launch. A successful signed upgrade reopened a Unicode path with spaces, the 5–10 second trim, 10 second playhead and saved preferences. Production verification also rejects invalid Windows x64 images before handoff.
- Run the release tests and the separate signing checks in docs/updates.md. The private release list check requires a signed-in Windows account.

## Archived 0.1.0 verification
Tested in Windows at 125% scaling on December 18 and 20, 2026. The original 0.1.0 build used a multi-file portable folder and ZIP.

| Artifact | SHA-256 |
| --- | --- |
| D:\Codex\Apps\Saber\dist\Saber.exe | 1B5278F0345539DE4349DC6D8F7926258BFA760E1F786101BD173CCEFE495AB3 |
| D:\Codex\Apps\Saber\Saber-Windows-x64.zip | 124409073AF7B39861F53C23A6BD4C54456930ADFB40B186620ED268D415EF63 |

## Visual checks

- [Direct scale](Direct-scale.png) and [50% muted](Direct-scale-50.png) show the native export view at 125% Windows scaling. SABER_SCALE_TEST in the QA build uses E to open Export, H for an inert track click, AB for an off-center drag to 49%, CD and FG for coalesced releases at 25% and 100%. Left moved to 99%, End restored 100%, and I, J, Enter set 37% (710 × 400). A rotated H.264 sample at 50% showed 540 × 960, matching the actual NVENC output.

- The video transition finishes at 380 ms, the glass at 440 ms, and the moving halo at 940 ms after the reveal starts. In the December 18 raw 1475 × 988 recording at (823, 383), blue levels eased through 91, 90, 88, 87 and 86 before holding at 86 on the paused Sunset frame.

- The [loading recording](Loading.mp4) shows the first video opening and two switches between 16:9 and ultrawide clips. Captured at 30 fps from the offscreen build with synthetic drops. To reproduce, set SABER_SWITCH_TEST to a folder containing Aurora.mp4, Sunset.mp4 and an invalid Bad.mp4. Send A, B or D to select each file in the QA build.
- The standard release also opened both generated clips through the native Windows picker. An invalid replacement left the previous eight-second clip paused at five seconds with its three-second selection intact. Selecting the first clip again worked. Separate offscreen checks covered cancellation with Escape and switching with motion disabled.

- [Resting](Preview.png), [hovered](Hover.png) and [motion recording](Motion.mp4) show the current stack. The recording used the offscreen input harness. The [hover detail](Hover.mp4) shows the glow moving for a 4.4 second hold, then easing away over 620 ms. In the December 18 check, the top stayed at row 187 through hover and exit. A tap about 67 ms into the next hover moved the top to row 222 and back through 207 and 197 to 187. In the packaged application both the center and extended top opened the Windows file picker. The transparent corner had no effect.
- [Scrub comparison](Scrub.png) shows the moving preview on the left and the settled video on the right. A generated 2560 × 1080 H.264 recording with 287 numbered frames at 60 fps matched the duration and frame rate in the reported example. The offscreen test drove both directions over a warm cache. The samples showed frames 18, 60, 117, 185, 237, 258 and 92 in both runs. Release landed on frame 92. This tests frame selection with synthetic input, not physical input latency or the user's actual file.
- For repeat checks build with the qa feature. Set SABER_GLASS_TEST to 1 and send H, L, H, C for hover, leave, re-entry and tap. For the scrub check set only SABER_SCRUB_TEST to 1, open a numbered clip as the first argument, then send A through H in order. Compare the displayed numbers across two passes, once about 30 ms after each step and once after the full-resolution seek settles.
- Preview frames can be approximate on variable frame rate sources or when sampling at a reduced rate. Larger files can fall back to the original decoder. These checks do not establish display frame pacing or comparative performance across machines.

## Editing checks

- Earlier testing with legacy settings 41 1 0 produced a silent H.264 file tagged h264_nvenc. Reduce motion saved 41 0, held the same hovered image for a second, reopened enabled on restart, and saved 41 1 when switched off. F1 stayed open with reduced motion.

- The fresh ZIP extraction matched every SHA-256 entry. The Windows shell listed the dist executable for MP4, MOV, MKV and WebM. Open with registration leaves the current default apps in place.
- The portable smoke test launched with a local path from a different working directory. Arrow seek, period frame step, C twice and E opened a five-second export. All 150 decoded FFV1 frames matched source frames 151 through 300 inclusive. The 50% output was a silent H.264 MP4 at 320 × 180. The M4A contained AAC with no video. Full clip stream copy preserved the video and audio packet hashes, including the negative-time AAC priming packet. The source hash was unchanged.
- The offscreen interaction test used a synthetic file drop, dragged both range handles, scrubbed, reset, exercised the Clear–Matte slider, confirmed preference persistence and received a successful Ctrl+E export. A manual Explorer drag was not part of this test.
- Additional media checks during development covered NVIDIA NVENC, H.264 with stereo AAC for Discord, HEVC input, MP4 cover art omission and retention, plus silent 30 fps output. Display playback has not been tested on a physical panel. Lossless stream copying can include additional frames. One 5 second selection produced a 5.067 second file.
- Formatting, strict release Clippy and all 21 release tests passed. The dependency audit passed on the same lockfile. The QA scripts are in the qa folder.
