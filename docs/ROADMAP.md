# Glimvo roadmap

## Current release

See [the changelog](../CHANGELOG.md) for delivered features and [versioning](VERSIONING.md) for release rules. Capture and annotation stay local. The tray waits for Windows messages. Timers run only during recording, preview dismissal and active Settings scroll animation.

## Optional update interface

A future manually invoked `Updater::check_and_replace(current_version, executable_path)` returns unchanged, staged for restart, or an error. Keep it disabled until releases are approved. Require authenticated metadata and a verified signed artifact before staging. Preserve local settings and the previous working build. No scheduling, background network requests or telemetry.

## Linux - experimental / untested on real desktop

The [independent X11 prototype](../experimental/linux/README.md) saves a visible root window to PNG. Its Ubuntu job uses Xvfb. Real Xorg desktops, mixed-DPI displays and compositors still need testing. Wayland needs a separate consent-based portal implementation. The Windows executable and installer contain no Linux code or dependencies.

## Limits and next priorities

1. **Field verification** - Test 100%/150% displays on both sides of the primary, Explorer restarts and clipboard contention. Capture is limited to 64 megapixels and 32,767 pixels per edge. Scrolling capture is capped at 128 MiB and 32,000 rows. Check additional GPU-rendered windows. If a window cannot render its own surface or returns a blank client, the fallback captures visible pixels and may include overlapping windows. Protected video and partial hardware overlays may remain black.
2. **Recording** - Silent MP4 recording uses Windows Media Foundation at 30 or 60 fps, up to 1920×1080 for 30 minutes. H.264 is the default and the fallback if HEVC cannot start. Glimvo retries H.264 in software if needed. MP4 frame dimensions are even and at least 34 pixels per side. GIF targets 10 fps, up to 960×720 for two minutes. It saves changed regions with a local palette of up to 256 colors. Larger selections scale down. Test window tracking across displays with different DPI settings and measure dropped frames under sustained load.
3. **Editing and capture** - Improve scrolling matches for dynamic pages, add zoom for long screenshots and test monitor transitions with different scaling factors. Preserve offline defaults.

## Before 1.0.0

Group related files and review the full codebase for broken or obsolete behavior and unnecessary comments. Test capture, editing, recording and installation end to end in English and Arabic. Check performance and prepare the release notes before opening the project to outside contributions.
