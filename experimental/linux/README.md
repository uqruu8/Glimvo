# Glimvo X11 experiment

**Experimental / untested on real desktop.** This standalone Rust crate captures the visible root window on a local X11 display. It writes a single RGB PNG with owner-only file permissions and refuses to overwrite files. Use a new destination for each capture.

```sh
cd experimental/linux
cargo test --locked
cargo run --locked -- "$HOME/glimvo-test.png"
```

The prototype accepts a 24-bit TrueColor display with little-endian BGRX storage, up to 16,777,216 pixels. It has no GUI, tray, shortcuts, clipboard, editor or recording. The X11 root image may include private information from every visible window. Wayland sessions are rejected. A future Wayland path needs a user-approved desktop portal.

The separate [Linux workflow](../../.github/workflows/linux-experimental.yml) checks compilation, unit tests and a known-color root capture on Xvfb. It never packages a Linux release.

## Platform boundaries

The main crate currently keeps Windows code in `src/`, without a `src/platform/windows` tree. This experiment has its own manifest, lockfile and target directory. It has no path dependency on the Windows binary and does not run its resource compiler.

| Candidate for later sharing | Boundary to separate first |
| --- | --- |
| Area intersection and image buffers in `model.rs` | Keep display enumeration and native handles in Windows code. |
| Filename tokens and preferences | Supply date fields separately from SYSTEMTIME. Keep path validation, platform defaults and file access local to each OS. |
| Language catalogs and fallback | Split catalog generation from the Windows resource step in `build.rs`. |
| PNG, GIF and MJPEG AVI encoding | Separate the pixel format, encoder and writer from Win32 capture, cursor tracking and recording control. |

Extract shared code once a second desktop implementation can exercise it. Manual checks still needed include a real Xorg compositor, multiple monitors, mixed scaling, color layouts and a portal-based Wayland prototype.
