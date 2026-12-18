# Release versioning

Use Semantic Versioning with three numeric components, MAJOR.MINOR.PATCH.

| Change | Bump | Example from 0.6.0 |
| --- | --- | --- |
| Bug fix or small tweak | PATCH | 0.6.1 |
| New feature or meaningful compatible upgrade | MINOR, reset PATCH | 0.7.0 |
| First stable release or breaking change | MAJOR, reset MINOR and PATCH | 1.0.0 |

For an unreleased milestone, keep its version until the artifact is finalized. Do not reuse a published version. Windows version components must fit unsigned 16-bit integers.

1. Set the version in Cargo.toml. Cargo updates Cargo.lock. The build script generates the Windows resource from assets/windows.rc. The tray menu and About dialog read the Cargo package version.
2. Move the relevant Unreleased notes to a dated section in CHANGELOG.md. Retain the Unreleased heading and update README.md.
3. Run formatting, Clippy, tests, the release build and optional packaged-binary tests described in README.md. Check FileVersion and ProductVersion in Windows file properties.
4. Copy the verified executable and current documentation into dist/Glimvo. Preserve local preferences and exclude them from any future release archive. Compare the SHA-256 hashes of the build and packaged EXE.
5. For an explicitly approved future GitHub release, use a tag of the form vMAJOR.MINOR.PATCH and the matching changelog entry. No automatic publication or update check runs.
