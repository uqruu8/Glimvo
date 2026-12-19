# Contributing to Glimvo

Keep the Windows 10 x64 capture path fast, offline and usable with the keyboard. Open an issue before adding an external dependency, a background process or a new storage format. Use [private reporting](SECURITY.md) for sensitive issues.

Use stable Rust MSVC with the Windows SDK, rustfmt and Clippy. Set `RC` to the absolute path of `rc.exe` if the SDK lives outside its usual location. Keep each change focused and include a regression test. Update both language catalogs and check Arabic layout for UI changes. Keep Rust self-describing and comment-free.

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
```

## Desktop checks

For capture, recording or tray changes, close the running instance and use an isolated Windows desktop.

```powershell
$env:GLIMVO_SMOKE_EXE = "$PWD\target\release\glimvo.exe"
cargo test --locked -- --ignored --nocapture --test-threads=1
```

The optional tests overlap two controlled windows, compare the covered pixels with a reference, exercise recording and measure tray resources. Desktop samples stay in memory. Synthetic codec fixtures go to `tmp/`. Set `GLIMVO_PROFILE=1` to exercise the region, MP4 and GIF selectors. Set `GLIMVO_PREVIEWS=1` when running the standard tests to render both Settings layouts locally.

To measure GIF palette selection, run `cargo test --locked --release --bin glimvo palette_timing -- --ignored --nocapture`. It reports median and 95th percentile times for 960×720 frames, excluding capture and GIF compression.

Include before/after executable size, peak memory during use, idle working set and CPU sample duration. Test cancellation and error handling. Never attach personal screenshots, configuration files or generated binaries.

## Settings and translations

Create scrolling controls in the Settings body group, with coordinates in the same 96 DPI layout as the card. The pane measures visible controls and handles scrolling, clipping and keyboard focus. Keep the header, sidebar and footer outside this group.

See [Adding a language](i18n/README.md) for the application catalogs. For another README, copy `README.md` to `README.<language>.md`, for example `README.fr.md`. Add its native language name to the first line of every README. Keep download URLs, measurements and shortcuts in sync. Use [real screenshots](docs/screenshots/README.md) from the relevant language.

Add a short user-facing note under **Unreleased** in [CHANGELOG.md](CHANGELOG.md). The maintainer handles release numbers using [VERSIONING.md](docs/VERSIONING.md).
