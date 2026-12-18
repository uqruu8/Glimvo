# Glimvo 0.6.1

## Download for Windows 10 and 11 x64

- **[Installer (recommended)](https://github.com/uqruu8/Glimvo/releases/download/v0.6.1/Glimvo-0.6.1-setup-x64.exe)** installs for your user account and adds Glimvo to the Start menu. Desktop and startup shortcuts are optional.
- **[Portable EXE](https://github.com/uqruu8/Glimvo/releases/download/v0.6.1/Glimvo-0.6.1-portable-x64.exe)** runs directly from a writable folder. No extraction or supporting files are needed. Glimvo creates `glimvo.ini` beside the EXE when you first apply settings or switch languages.

Exit Glimvo before upgrading. Keep your existing `glimvo.ini` alongside the new executable to retain preferences. Both downloads are unsigned. Compare `Get-FileHash` output with [SHA256SUMS.txt](https://github.com/uqruu8/Glimvo/releases/download/v0.6.1/SHA256SUMS.txt).

Left-click the violet G in the notification area to select a region. Right-click for all commands and Settings.

## Settings

Use **General** for language, folder and filename. **Capture** controls editing, copying, saving and preview. **Shortcuts** records key combinations. **Appearance** previews the settings theme and accent color. **About** shows the version and license. Ctrl+Tab cycles through pages. Arabic mirrors the layout and keeps paths and shortcut names left to right.

## Shortcuts

| Default | Action |
| --- | --- |
| PrtScr | Drag to capture a region |
| Shift+PrtScr | Capture all monitors |
| Ctrl+PrtScr | Hover to highlight a window, click to capture |
| Ctrl+Shift+R | Choose an AVI target or stop recording |
| Ctrl+Shift+G | Choose a GIF target or stop recording |
| Enter | Confirm the highlighted window for capture or recording |
| Space | Reuse the last drawn region in a region, edit or recording selector |
| Esc or right-click | Cancel selection |

The overlay freezes the desktop. It captures visible pixels inside the selected window's frame, including any overlap from other windows. The frame is clipped to the virtual desktop. Protected video and hardware overlays may appear black.

Use arrows for one-pixel adjustments, Shift+arrows for ten. Dragging shows dimensions, coordinates and pixel color. **Repeat region** in the tray captures the previous rectangle again. Press Space before dragging to reuse the last rectangle from a capture or recording. It lasts until exit.

A shortcut marked **!** is already in use. The tray command remains available. Click its shortcut in Settings, press a new combination and choose **Apply**. Esc cancels recording a shortcut. Use PrtScr, a function key, or a letter or digit with Ctrl, Alt or Win. **Reset shortcuts** restores the defaults.

## Output

**Browse** selects a folder. **Open** creates it if needed and opens Explorer. The default is `%USERPROFILE%\Pictures\Glimvo`. Click a filename token to insert it at the caret. The preview uses the local clock and an example region. Duplicate names get numbered suffixes. Use a full drive-letter path. UNC paths, device names, relative components, alternate streams and invalid Windows filename characters are rejected.

Choose copy, PNG save or both. **Edit first** delays export until **Done**. **Preview** shows a short-lived thumbnail with copy, edit, pin and folder actions. Hover to pause, right-click to dismiss. Edit from the preview creates a new export. Use Edit first when the original must stay off disk and out of the clipboard.

Language changes apply immediately and persist in `glimvo.ini` beside the executable. Other preferences use **Apply**. The application has no network worker or telemetry. Glimvo requests exclusion from Windows clipboard history and cloud sync. Current clipboard readers and folder synchronization can still copy content. See [capture privacy](SECURITY.md).

## Editing

Drag to draw, crop, pixelate, highlight or redact. **Redact** replaces covered pixels with black and clears undo and redo history. Use **Edit first** for sensitive captures. Existing copies and pins are unaffected. For labels, choose Text, type and click on the image. Ctrl+Z and Ctrl+Y undo and redo. Ctrl+S finishes. Esc during a drag cancels that gesture. A failed export reopens the editor. Drag a pin to move it and right-click to close.

## Scrolling and recording

Choose **Scrolling capture**, exclude fixed headers and scrollbars, scroll half a page and press the region shortcut to append. Click the tray icon to finish. The algorithm requires at least 20% overlap and 24 matching rows. Review joins before saving.

For AVI or GIF, click a window or press Enter to follow it, or drag to record a fixed region. The output size stays fixed. When the shape changes, black bars preserve the aspect ratio. Recording uses visible pixels, including overlapping windows. Closing, hiding, minimizing or moving the target fully off-screen ends the recording and finalizes captured frames. Recordings always save to disk. Click the stop icon or repeat a recording shortcut. Exit waits for outstanding writes. See [limits and roadmap](ROADMAP.md), [translations](i18n/README.md) and [brand assets](BRAND.md).

[Release notes](CHANGELOG.md) · [Versioning](VERSIONING.md) · [Contributing](CONTRIBUTING.md) · [Maintaining](MAINTAINING.md) · [MIT license](LICENSE)

## Contributor map

- `main.rs` routes Win32 events and background completions. The UI thread sleeps between messages.
- `screen.rs` owns native bitmaps and clipboard transfers. `selector.rs` handles region feedback, and `scroll.rs` joins matching document rows.
- `model.rs` holds configuration, geometry and PNG output. `record.rs` streams MJPEG or GIF.
- `ui.rs`, `theme.rs`, `editor.rs` and `pin.rs` implement controls and tools. `i18n.rs` reads static tables generated by `build.rs`.

## Build and verify

Use a current stable Rust MSVC toolchain with Windows SDK (including rc.exe) and MSVC build tools. If the SDK is installed in a custom location, set `RC` to the absolute path of its `rc.exe`. The project uses Rust 2024 and Win32 bindings. The release build is in `target\release\glimvo.exe`.

```powershell
$env:CARGO_HOME = "$PWD\.cargo-local"
$env:CARGO_BUILD_JOBS = '2'
cargo fmt --all -- --check
cargo clippy --all-targets
cargo test
cargo build --release
$env:GLIMVO_SMOKE_EXE = "$PWD\target\release\glimvo.exe"
cargo test -- --ignored --nocapture --test-threads=1
```

Set `$env:GLIMVO_PROFILE='1'` to include three brief selector sessions (region, AVI, GIF) with simulated pointer motion and automatic cancellation. Exit any existing Glimvo instance before the optional tests. They exercise a temporary blank tracking window, sample the desktop in memory without saving it, generate synthetic video fixtures under `tmp` and launch a temporary tray process to measure CPU, memory and GDI and USER objects. See [ROADMAP.md](ROADMAP.md) for limits and validation scope.
