# Glimvo roadmap

## Current release

See [the changelog](CHANGELOG.md) for delivered features and [versioning](VERSIONING.md) for release rules. Capture and annotation stay local. The tray waits for Windows messages. Timers only run during recording or while the temporary preview is visible.

## Optional update interface

A future manually invoked `Updater::check_and_replace(current_version, executable_path)` returns unchanged, staged for restart, or an error. Keep it disabled until releases are approved. Require authenticated metadata and a verified signed artifact before staging. Preserve local settings and the previous working build. No scheduling, background network requests or telemetry.

## Limits and next priorities

1. **Field verification** — Test 100%/150% displays on both sides of the primary, Explorer restarts and clipboard contention. Capture is limited to 64 megapixels and 32,767 pixels per edge. Scrolling is capped at 128 MiB and 32,000 rows. Window capture sees visible pixels, including occluders. Protected or hardware-overlay content may be black.
2. **Recording** — Silent MJPEG AVI targets 12 fps up to 1920x1080 and stops at roughly 1.9 GB or 30 minutes. GIF targets 10 fps up to 960x720, uses a fixed 256-color palette and stops after two minutes. Larger selections scale down. Test window tracking across mixed-DPI displays, especially when the visible area changes aspect ratio. CPU encoding can drop frames. Profile sustained load before considering Windows hardware H.264 and optional audio.
3. **Editing and capture** — Improve scrolling matches for dynamic pages, add zoom for long screenshots and test monitor transitions with different scaling factors. Preserve offline defaults.
