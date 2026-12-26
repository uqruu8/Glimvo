**English** | [العربية](README.ar.md)


<div align="center">

<a href="https://github.com/uqruu8/Glimvo">
  <img src="assets/banner.svg" alt="Glimvo | Offline screen capture and recording" width="100%" />
</a>

<br />

<a href="https://github.com/uqruu8/Glimvo/releases/latest">
  <img src="https://img.shields.io/github/v/release/uqruu8/Glimvo?style=flat-square&color=8955bd" alt="Latest Release" />
</a>
<a href="https://github.com/uqruu8/Glimvo/releases">
  <img src="https://img.shields.io/github/downloads/uqruu8/Glimvo/total?style=flat-square&color=8955bd" alt="Downloads" />
</a>
<a href="LICENSE">
  <img src="https://img.shields.io/github/license/uqruu8/Glimvo?style=flat-square" alt="License" />
</a>

</div>



Glimvo is a small, offline screen capture and recording app for Windows 10 and 11 x64. It lives in the system tray so you can grab a screenshot, mark it up and paste it without opening a separate editor. The app is written entirely in Rust and uses native Windows APIs. No account, uploads or telemetry.

## Download Glimvo 1.7.0

**[Install Glimvo for Windows x64](https://github.com/uqruu8/Glimvo/releases/download/v1.7.0/Glimvo-1.7.0-setup-x64.exe)** (recommended) · **[Portable EXE](https://github.com/uqruu8/Glimvo/releases/download/v1.7.0/Glimvo-1.7.0-portable-x64.exe)** · [SHA-256](https://github.com/uqruu8/Glimvo/releases/download/v1.7.0/SHA256SUMS.txt)

The installer adds a Start menu shortcut for your account. Desktop and startup shortcuts are optional. The portable version runs from one file in a writable folder. Settings are saved beside the EXE in `glimvo.ini`. Glimvo keeps the previous settings in `glimvo.ini.bak` for recovery.

Glimvo contacts GitHub only when you choose **Check for updates** in the tray menu. If a newer version is available or the check fails, choose **Yes** to open the [latest release](https://github.com/uqruu8/Glimvo/releases/latest) in your browser. Glimvo never downloads or installs updates automatically.

Finish edits and recordings before upgrading. Setup can ask to close Glimvo. Exit the portable app before replacing it. Both files are unsigned. You can check the SHA-256 hash of your download against the list above.

On Windows 10, Glimvo used about 8 MiB of memory at idle and recorded 0 ms of CPU time over five seconds. It runs no idle timers. Memory use varies with the display and open tools.

## Quick start

Left-click the violet G in the tray to select a region. Right-click for Settings and other tools. By default, Glimvo copies the image for `Ctrl+V` and saves a PNG in `Pictures\Glimvo`.

Copied images can appear in Windows clipboard history (`Win+V`) by default. Glimvo asks Windows to keep redacted images out of history and all captures out of cloud sync. Turn off **Allow clipboard history** in **Settings → Privacy** to exclude all captures from history.

| Default shortcut | Action |
| --- | --- |
| `PrtScr` | Drag to capture a region |
| `Shift+PrtScr` | Capture all monitors |
| `Ctrl+PrtScr` | Click a window to capture it |
| `Ctrl+Shift+R` | Start or stop an MP4 recording |
| `Ctrl+Shift+G` | Start or stop a GIF recording |

Press `Esc` or right-click to cancel a selection. A `!` means another app owns that shortcut. Change it in **Settings → Shortcuts** or use the tray menu.

## Recording

To hide the pointer in MP4 and GIF recordings, turn off **Show the pointer in recordings** under **Settings → Capture**. Glimvo requests a stop when the display resolution changes or Windows prepares to sleep.

Click a window to follow it or drag to record a fixed region. Press `Space` to reuse your last region. Stop with the same shortcut or click the tray icon. Both formats are silent.

- Choose **Record video** for gradients, rich colors or fast motion. MP4 defaults to H.264 at 30 fps. Under **Settings → Capture**, you can select 60 fps or choose HEVC when available.
- Choose **Record GIF** for short demos with small changes. GIF supports up to 256 colors per frame.

MP4 uses Windows Media Foundation and records up to 1920×1080 for 30 minutes. GIF records up to 960×720 at 10 fps for two minutes. Glimvo scales down larger selections.

## Capture and edit

- Turn on **Edit first** to review an image before copying or saving. Draw arrows, boxes, ellipses and pen strokes, add text, highlight or crop. **Redact** overwrites pixels and clears undo history.
- Hold `Ctrl` and drag to move your latest annotation, or use `Ctrl` and the arrow keys to nudge it one pixel. Press `Esc` during the drag to cancel. Cropping, pixelation and redaction end this option.
- Choose **Steps** and click to number each step. Drag before releasing to adjust the position. Undo also rolls back the counter.
- Click the value or scroll over it to change pixel block size, text size, step size or highlight opacity. At 100%, pixel blocks are 14 × 14 pixels. Use **Redact** for sensitive details.
- Undo with `Ctrl+Z`. Redo with `Ctrl+Y` or `Ctrl+Shift+Z`. Changing a tool setting keeps your redo history. Inside the text field, editing shortcuts apply to the text.
- Choose **Color** and **Width** for arrows, boxes, ellipses and freehand strokes. These choices apply to new strokes until you close the editor.
- In the editor, zoom with `Ctrl` + mouse wheel or `Ctrl` + `+` / `-`. Pan with the arrow keys, scroll vertically with the wheel, hold `Space` and drag to pan, or press `Ctrl+0` to fit.
- For keyboard selection, press `Enter` at each corner. The arrow keys move one pixel, or ten with `Shift`.
- Pin a capture above other windows. For a long page, choose **Scrolling capture**, scroll part of a page and press the region shortcut to append each view. Click the tray icon to finish.
- Window capture and recording ask the selected window to draw its own image, even when covered. If that fails or returns a blank frame, the visible screen area is used and may include other windows. Glimvo opens these screenshots in the editor before copying or saving. Check recordings before sharing.
- In **Appearance**, choose dark, light or system mode and one of six accents. If the window is short, use the wheel or Page Up/Down to scroll the card.

![Glimvo editor showing numbered steps and an arrow on the Appearance settings](docs/screenshots/settings-en.png)

## Project

[Contributing and building](CONTRIBUTING.md) · [Add a language](i18n/README.md) · [Security](SECURITY.md) · [MIT license](LICENSE) · [Release notes](CHANGELOG.md) · [Limits](docs/ROADMAP.md)

The [experimental Linux X11 prototype](experimental/linux/README.md) is separate from the Windows app. It has only been tested on a virtual display.
