**English** | [العربية](README.ar.md)

# Glimvo 0.7.0

Glimvo is a small, offline screen capture and recording app for Windows 10 and 11 x64. It lives in the system tray so you can grab a screenshot, mark it up and paste it without opening a separate editor. The app is written entirely in Rust and uses native Windows APIs. No account, uploads or telemetry.

## Download

**[Install Glimvo](https://github.com/uqruu8/Glimvo/releases/download/v0.7.0/Glimvo-0.7.0-setup-x64.exe)** (recommended) · **[Run the portable EXE](https://github.com/uqruu8/Glimvo/releases/download/v0.7.0/Glimvo-0.7.0-portable-x64.exe)**

The installer adds a Start menu shortcut for your account. Desktop and startup shortcuts are optional. The portable version runs from one file in a writable folder. It creates `glimvo.ini` beside the EXE when you first apply settings or change language.

Exit Glimvo before upgrading. Both downloads are unsigned. Check your file against [SHA256SUMS.txt](https://github.com/uqruu8/Glimvo/releases/download/v0.7.0/SHA256SUMS.txt).

**Measured on Windows 10** · 687 KiB portable EXE · 8.77 MiB idle working set after launch · 0 ms CPU over five seconds · no idle timers. Memory use varies with the display and open tools.

## Quick start

Left-click the violet G in the tray to select a region. Right-click for Settings and other tools. By default, Glimvo copies the image for `Ctrl+V` and saves a PNG in `Pictures\Glimvo`. It requests exclusion from Windows clipboard history and cloud sync.

| Default shortcut | Action |
| --- | --- |
| `PrtScr` | Drag to capture a region |
| `Shift+PrtScr` | Capture all monitors |
| `Ctrl+PrtScr` | Click a window to capture it |
| `Ctrl+Shift+R` | Start or stop an AVI recording |
| `Ctrl+Shift+G` | Start or stop a GIF recording |

For a recording, click a window to follow it or drag to record a fixed region. Recordings are silent. Press `Esc` or right-click to cancel a selection. A `!` means another app owns that shortcut. Change it in **Settings → Shortcuts** or use the tray menu.

## Capture and edit

- Turn on **Edit first** to review an image before copying or saving. Draw arrows, boxes, ellipses and pen strokes, add text, highlight or crop. **Redact** overwrites pixels and clears undo history.
- Pin a capture above other windows. For a long page, choose **Scrolling capture**, scroll part of a page and press the region shortcut to append each view. Click the tray icon to finish.
- Window capture and recording ask the selected window to draw its own image, even when covered. If that fails or returns a blank frame, the visible screen area is used and may include other windows. Check sensitive captures before sharing.
- In **Appearance**, choose dark, light or system mode and one of six accents. If the window is short, use the wheel or Page Up/Down to scroll the card.

![Glimvo Appearance settings in dark mode with six accents](docs/screenshots/settings-en.png)

## Project

[Contributing and building](CONTRIBUTING.md) · [Add a language](i18n/README.md) · [Security](SECURITY.md) · [MIT license](LICENSE) · [Release notes](CHANGELOG.md) · [Limits](ROADMAP.md)

The [experimental Linux X11 prototype](experimental/linux/README.md) is separate from the Windows app. It has only been tested on a virtual display.
