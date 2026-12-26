# Changelog

## Unreleased

- Correct the English and Arabic guides so they describe `glimvo.ini` beside the executable and the published v1.7.2 portable size of 684.0 KiB (`700,416` bytes).

## 1.7.2 - 2026-12-26

- Use `x64compatible` architecture directives in the installer script.

## 1.7.1 - 2026-12-26

- Make Settings sidebar tab switching instant and clean, fixing the stuck highlight artifact between tabs.
- Update vector icon assets (`Glimvo.svg` and `mark.svg`) and align tray icon size checks.

## 1.7.0 - 2026-12-26

- Redesign Settings and the Annotate editor as frameless rounded windows with glassy backdrop gradients, soft layered shadows, clean pill controls, and custom window buttons.
- Add lightweight on-demand sliding animations for Settings navigation tabs, switches, language pills, segmented options, and active editor tool transitions without idle CPU usage.
- Unify Toast, Pin, and capture HUD styling with the updated neutral dark/light themes, rounded corners, and clean controls without system border outlines.

## 1.6.0 - 2026-12-22

- Keep tools beside the image in larger windows and above it in smaller ones. The toolbar follows the interface language.
- Number steps with a click. Move the latest annotation with Ctrl and drag, or nudge it with Ctrl and the arrow keys.
- Adjust drawing color, line width, text size, step size, pixel block size and highlight opacity. Changing a setting keeps redo history.
- Disable unavailable undo and redo actions. Redaction still clears both histories.

## 1.5.1 - 2026-12-22

- Prevent the edges of the capture hint from flickering during fast pointer movement before a drag.

## 1.5.0 - 2026-12-22

- Keep shared selection edges visible while dragging and show dimensions above coordinates and pixel color.
- Group editor tools by task and show language names in their own language.
- Ignore stale preview timeouts after hovering over a capture.

## 1.4.0 - 2026-12-22

- Refresh the app, installer and tray icons. Recording uses a larger coral circle in place of the amber square.
- Warm the dark UI palette and add local English and Arabic README banners.

## 1.3.0 - 2026-12-22

- Show or hide the pointer in MP4 and GIF recordings under **Settings → Capture**. It stays visible by default.
- Glimvo requests a clean stop when the display resolution changes or Windows prepares to sleep.

## 1.2.0 - 2026-12-21

- Zoom in on long captures with Ctrl and the mouse wheel. Hold Space and drag to pan. Ctrl+0 fits the image to the window.
- Select a region with the keyboard. Press Enter at each corner and use the arrow keys for precise adjustments.
- Small edits keep just the affected rows for undo. Pinned images stay unchanged.
- Setup can ask Windows to close a running copy before upgrading. Finish any recording or edit first.

## 1.1.0 - 2026-12-21

- Check for updates from the tray. Glimvo contacts GitHub only when you ask.
- Review the visible screen area before a window capture is copied or saved if Windows cannot capture the window directly.
- Clipboard history now lives under **Privacy**. Automatic copying stays under **Capture**.
- Settings are verified before replacement. Glimvo keeps one backup and recovers valid fields individually.
- Scrolling capture handles fixed headers, footers and short final steps without adding duplicate views.

## 1.0.0 - 2026-12-19

- First stable release for Windows 10 and 11 x64. The portable EXE is 579.5 KiB (593,408 bytes).
- Fixed **Open captures** in the tray menu during a scrolling capture.
- Clarified capture, drawing and folder errors in English and Arabic.
- GIF recording checks the frame dimensions once at the start.
- Grouped the Windows source files by feature and refreshed both guides and Settings screenshots.

## 0.9.0 - 2026-12-19

- GIFs now save only the area that changed between frames, which reduces file size for small movements.
- GIFs preserve exact colors when the recorded area or the changed rectangle has up to 256 colors. An adaptive palette reduces banding in darker scenes with more colors.
- Fixed MP4 recording for narrow selections that Windows encoders could reject.
- Reduced the portable EXE from 624 KiB to 579 KiB (592,896 bytes).
- Corrected the recording limits and clipboard history guidance. Moved the project guides to `docs/` and updated their links.

## 0.8.0 - 2026-12-19

- Added MP4 video recording (H.264/HEVC) via Windows Media Foundation with 30 and 60 FPS options and high-resolution frame pacing.
- Renamed video recording labels to Record video / تسجيل فيديو.
- Enabled Win+V Clipboard History by default while keeping redacted captures excluded.
- Added error mapping, failed-write cleanup and Media Foundation decode tests for MP4 recording.

## 0.7.0 - 2026-12-19

- Window screenshots and AVI/GIF recordings now request the selected window's own image, even behind other windows. If Windows returns an empty image, Glimvo uses the visible desktop area.
- Fixed inconsistent image pasting with opaque clipboard formats, a PNG option and longer retries when another app holds the clipboard.
- The editor presents each frame in one pass. Arrows, boxes, ellipses, freehand strokes and highlights use the same anti-aliased rendering in the preview and the saved PNG.
- Settings has smoother card edges, switches and selection rings. Choose from six accents, including warm amber and deep crimson, in dark or light mode.
- Resize Settings vertically. The card scrolls with the mouse wheel, Page Up/Down or the scrollbar while navigation and actions stay in place.
- English and Arabic guides include direct downloads and screenshots. A separate Linux X11 experiment is available in source only, experimental / untested on real desktop.

## 0.6.1 - 2026-12-18

- Choose a per-user Windows installer or a single portable executable. Both support English and Arabic.
- Start Menu access is included with Setup. Desktop and startup shortcuts are optional.
- Replaced the release ZIP with direct downloads and a shared SHA-256 checksum file.

## 0.6.0 - 2026-12-18

- Organized Settings into five pages with keyboard navigation and a mirrored Arabic layout.
- Added pill switches, instant language selection and shortcut conflict badges.
- Added dark, light and system settings themes with four accent colors. Existing preferences load without migration.

## 0.5.0 - 2026-12-18

- Record a moving window with a click or drag out a fixed AVI or GIF region. Press Enter to choose a window or Space to reuse the last region.
- Redact now overwrites the selected pixels and clears editor history. Clipboard copies request exclusion from Windows history and cloud sync.
- Tightened filename, folder and preferences validation. Added image, scrolling and encoder limits and switched folder opening to Windows Shell items.
- Added an MIT license, contributor and security guides, maintainer review rules, issue and PR templates and local Windows CI configuration.

## 0.4.0 - 2026-12-18

- Added an interactive window picker, a pixel and color HUD, repeat-region capture and a temporary preview with copy, edit, pin and folder actions.
- Added a native folder picker, filename chips, live preview, instant language changes and shortcut recording with conflict indicators.
- Switched capture defaults to PrtScr, Shift+PrtScr and Ctrl+PrtScr. Recording uses Ctrl+Shift+R and Ctrl+Shift+G. Custom legacy bindings are preserved.
- Unified Windows version metadata with Cargo and added optional runtime profiling.

## 0.3.1 - 2026-12-18

- Preserved edits after failed exports, prevented duplicate submissions and reduced memory use for pins.
- Restored the tray icon after Explorer restarts and added recording duration.

## 0.3.0 - 2026-12-18

- Introduced Glimvo branding, embedded icons, English and Arabic catalogs and RTL controls.
- Moved clipboard retries off the UI thread and reduced image processing allocations.

## 0.2.0 - 2026-12-18

- Added manual scrolling capture, redaction, highlighting, redo and DPI-aware control resizing.

## 0.1.0 - 2026-12-18

- Initial SnapRust build with region, desktop and window capture, PNG, clipboard, annotation, pins and silent AVI/GIF recording.
