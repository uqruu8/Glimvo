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
<a href="https://github.com/microsoft/winget-pkgs/pull/518418">
  <img src="https://img.shields.io/badge/winget-uqruu8.Glimvo-8955bd?style=flat-square" alt="winget" />
</a>

</div>

Glimvo is a fast, offline screen capture and recording app for Windows 10 and 11 (x64). It lives quietly in your system tray so you can grab a screenshot, annotate it, and paste it right away—without opening a separate editor. Built entirely in Rust using native Windows APIs: no accounts, no cloud uploads, and no telemetry.

- **Lightweight by design:** **684.0 KiB** (`700,416` bytes) portable app size, **~8.5 MiB** of RAM at idle, and **0% CPU** in the background (no idle timers).
- **Privacy-first:** Captures stay on this PC. Redacted captures are excluded from Windows clipboard history, and all captures stay out of cloud sync. The app contacts GitHub only when you choose **Check for updates**.
- **Built-in editor & recorder:** Annotate, blur, redact, number steps, pin captures, capture scrolling pages, and record silent MP4 or GIF clips.

<div align="center">
  <img src="docs/screenshots/settings-en.png" alt="Glimvo Annotate editor and General settings in dark mode" width="92%" />
</div>

## Performance at a glance

File size is the published v1.7.2 portable executable (`700,416` bytes). The other rows were measured on Windows 10 x64 with a 1920×1080 display using the v1.7.2 release build:

| What you do | Measured result | What it means |
| :--- | :--- | :--- |
| **App file size** | **684.0 KiB** (`700,416` bytes) | Single tiny executable for the published v1.7.2 portable build |
| **Launch to tray** | **0.17 s** (171 ms) | Ready almost instantly on startup |
| **Sitting idle in tray** | **~8.5 MiB RAM · 0% CPU** | Uses ~1.7 MiB private RAM and zero CPU (no background timers) |
| **Opening capture overlay** | **0.05 – 0.09 s** (47–90 ms) | Screen selection appears in under a tenth of a second |
| **Active selection → Idle** | **~28 MiB → ~12.2 MiB RAM** | Memory drops right back down with **0% CPU** as soon as you finish |
| **Editing a 4K screenshot** | **~0.23 s** (230 ms) | Adding markers, arrows, and undo/redo on `3840×2160` stays snappy |
| **GIF frame processing** | **1.4 – 5.7 ms** per frame | Easily keeps up with 10 fps (`960×720`) without bogging down |
| **Repeated open/close** | **0 leaked handles** | GDI/USER resources return cleanly to baseline after 12+ cycles |

## Download Glimvo 1.7.2

```powershell
winget install uqruu8.Glimvo
```

**[Installer (EXE)](https://github.com/uqruu8/Glimvo/releases/download/v1.7.2/Glimvo-1.7.2-setup-x64.exe)** *(recommended)* · **[Portable EXE](https://github.com/uqruu8/Glimvo/releases/download/v1.7.2/Glimvo-1.7.2-portable-x64.exe)** · [SHA-256](https://github.com/uqruu8/Glimvo/releases/download/v1.7.2/SHA256SUMS.txt)

- **Installer vs. Portable:** Setup adds a Start menu shortcut (desktop and startup shortcuts are optional). The portable build runs from a single file in any writable folder. Settings are saved beside the EXE in `glimvo.ini`. Glimvo keeps the previous settings in `glimvo.ini.bak` for recovery.
- **Manual updates only:** Glimvo only contacts GitHub when you click **Check for updates** in the tray menu. If a newer version is found (or the check fails), click **Yes** to open the [latest release](https://github.com/uqruu8/Glimvo/releases/latest) in your browser—nothing is ever downloaded or installed automatically.
- **Upgrading & verification:** Finish any edits or recordings before updating (Setup can close a running copy; exit the portable app before replacing it). Binaries are unsigned, so you can verify your download against `SHA256SUMS.txt`.

## Quick start

Left-click the violet **G** icon in the system tray to select a region, or right-click for Settings and other tools. By default, Glimvo copies captures to your clipboard (`Ctrl+V`) and saves a PNG to `Pictures\Glimvo`.

> **Clipboard privacy:** Windows clipboard history (`Win+V`) can store copied images by default. Glimvo asks Windows to keep redacted images out of history and all captures out of cloud sync. To exclude *all* captures from clipboard history, turn off **Allow clipboard history** under **Settings → Privacy**.

| Default shortcut | Action |
| --- | --- |
| `PrtScr` | Drag to capture a region |
| `Shift+PrtScr` | Capture all monitors |
| `Ctrl+PrtScr` | Click a window to capture it |
| `Ctrl+Shift+R` | Start or stop an MP4 recording |
| `Ctrl+Shift+G` | Start or stop a GIF recording |

Press `Esc` or right-click to cancel a selection. A `!` badge means another app already owns that shortcut—rebind it in **Settings → Shortcuts** or launch it from the tray menu.

## Recording

Click a window to follow it, or drag to record a fixed region. Press `Space` to reuse your last region, and press the same shortcut (or click the tray icon) to stop. Both formats are silent.

- **MP4 video:** Best for gradients, rich colors, and fast motion. Uses Windows Media Foundation (H.264 at 30 fps by default; switch to 60 fps or HEVC when available in **Settings → Capture**). Supports up to 1920×1080 for 30 minutes.
- **GIF:** Best for short demos with minimal motion (up to 256 colors per frame, 960×720 at 10 fps for 2 minutes). Larger selections are scaled down automatically.
- **Pointer & power safety:** Hide the cursor via **Settings → Capture → Show the pointer in recordings**. Glimvo cleanly stops recording if the display resolution changes or Windows enters sleep.

## Capture and edit

- **Annotate before saving:** Enable **Edit first** to review captures before copying or saving. Draw arrows, boxes, ellipses, and freehand pen strokes; add text, highlights, or crop.
- **Smart privacy tools:** Use **Pixelate** to blur areas, or **Redact** to permanently overwrite pixels with solid black and clear undo history.
- **Quick adjustments:** Hold `Ctrl` and drag to move your latest annotation, or press `Ctrl` + arrow keys to nudge it by 1 px (`Esc` cancels the drag; disabled after crop, pixelate, or redact).
- **Numbered steps:** Pick **Steps** and click to place sequential markers (drag before releasing to reposition). Undoing rolls back the counter.
- **Tool sizing & styles:** Click or scroll over the size control to adjust pixelation block size, text size, step size, or highlight opacity. Choose **Color** and **Width** for shapes and pen strokes. Use `Ctrl+Z` to undo and `Ctrl+Y` / `Ctrl+Shift+Z` to redo.
- **Zoom & pan:** In the editor, zoom with `Ctrl` + mouse wheel or `Ctrl` + `+` / `-`. Pan with arrow keys, scroll vertically with the wheel, hold `Space` and drag, or press `Ctrl+0` to fit.
- **Keyboard selection:** Press `Enter` at each corner; move 1 px with arrow keys or 10 px with `Shift` + arrows.
- **Pin & Scrolling capture:** Pin any capture above other windows. For long pages, choose **Scrolling capture**, scroll down step by step, and press the region shortcut to append each view—click the tray icon when done.
- **Covered windows:** Window capture and recording ask the target window to draw itself even when covered. If that fails or returns blank, Glimvo falls back to the visible screen area (and opens screenshots in the editor for review before copying/saving).
- **Appearance:** Switch between Dark, Light, or System themes and six accent colors under **Settings → Appearance** (scroll with the wheel or `Page Up`/`Page Down` on smaller screens).

## Project

[Contributing & building](CONTRIBUTING.md) · [Add a language](i18n/README.md) · [Security](SECURITY.md) · [MIT license](LICENSE) · [Release notes](CHANGELOG.md) · [Roadmap & limits](docs/ROADMAP.md)

The [experimental Linux X11 prototype](experimental/linux/README.md) is separate from the Windows app and has only been tested on a virtual display.
