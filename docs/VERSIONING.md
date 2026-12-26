# Release versioning

Use Semantic Versioning with three numeric components, MAJOR.MINOR.PATCH.

| Change | Bump | Example from 0.9.0 |
| --- | --- | --- |
| Bug fix or small tweak | PATCH | 0.9.1 |
| New feature or meaningful compatible upgrade | MINOR, reset PATCH | 0.10.0 |
| First stable release or breaking change | MAJOR, reset MINOR and PATCH | 1.0.0 |

For an unreleased milestone, keep its version until the artifact is finalized. Do not reuse a published version. Windows version components must fit unsigned 16-bit integers.

1. Set the version in Cargo.toml. Cargo updates Cargo.lock. The build script generates the Windows resource from assets/windows.rc. The tray menu and About dialog read the Cargo package version.
2. Move the relevant Unreleased notes to a dated section in CHANGELOG.md. Retain the Unreleased heading and update download links, verified sizes and screenshots in all README translations.
3. Run formatting, Clippy, tests, the release build and optional packaged-binary tests described in [Contributing](../CONTRIBUTING.md). Check FileVersion and ProductVersion in Windows file properties.
4. The Windows push workflow builds both executables from the same binary and tests both installer languages on a disposable runner. For a local build, run Inno Setup 7.1.1 with `ISCC.exe installer\glimvo.iss` after the release build. The installer script uses `x64compatible` architecture directives. The script reads ProductVersion from the EXE. Keep the versioned portable binary byte-identical to the installed app.
5. Verify that the tag and the successful Windows build point to the same commit. Download `windows-x64` from that build and check the archive digest. Smoke-test the portable file in an empty directory and generate `SHA256SUMS.txt` from the two final executables. Publish only those three files. Keep local preferences and captures private.
6. For an explicitly approved GitHub release, use a tag of the form vMAJOR.MINOR.PATCH and the matching changelog entry. No automatic publication or update check runs.

To rebuild an existing tag, run Windows checks from main with the tag as the source input. Verify the logged source revision against the tag before downloading the artifacts. The release step sets `RUSTFLAGS=-C target-feature=+crt-static` explicitly so older tags also build without a Visual C++ runtime installation. Check the final import list before publishing.
