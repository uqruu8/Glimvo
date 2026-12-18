# Contributing to Glimvo

Keep the Windows 10 x64 capture path fast, offline and usable with the keyboard. Open an issue before adding an external dependency, a background process or a new storage format. Use [private reporting](SECURITY.md) for sensitive issues.

Use stable Rust MSVC with the Windows SDK, rustfmt and Clippy. Keep each change focused and include a regression test. Update both language catalogs and check Arabic layout for UI changes. Keep Rust self-describing and comment-free. Document non-obvious constraints in the relevant guide.

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
```

For capture, recording or tray changes, run the optional checks in [README.md](README.md) on an isolated desktop. Include before/after executable size, peak memory during use, idle working set and CPU sample duration. Test cancellation and error handling. Never attach personal screenshots, configuration files or generated binaries.

Add a short user-facing note under **Unreleased** in [CHANGELOG.md](CHANGELOG.md). The maintainer handles release numbers using [VERSIONING.md](VERSIONING.md).
