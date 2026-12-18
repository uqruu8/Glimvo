# Security policy

The latest release and the current development branch receive fixes. Include your exact version, Windows build, affected feature, expected behavior and observed impact.

Use the repository's **Security → Report a vulnerability** option if enabled. Otherwise ask uqruu8 for a private channel without posting details. Keep sensitive material out of issues, pull requests, logs and CI artifacts. Use synthetic examples and wait for coordinated disclosure.

## Capture privacy

- Enable **Edit first** before capturing sensitive material. Redact overwrites covered image pixels and clears editor history. It cannot recall previous exports, pins, clipboard entries or backups. Pixelation is cosmetic.
- Window recording samples visible desktop pixels. Other windows and notifications can appear in the video. Check the recording before sharing.
- Glimvo uses [Windows clipboard formats](https://learn.microsoft.com/en-us/windows/win32/dataxchg/clipboard-formats) to request exclusion from clipboard history and cloud sync. Other clipboard readers can still access the current image. Turn off **Copy** when appropriate.
- Choose a trusted folder on a local drive. Drive letters can map to shares, links can redirect folders, and synchronization is controlled by Windows and other applications.
- Keep `glimvo.ini` beside the executable in a trusted writable directory. It must be a regular UTF-8 file no larger than 16 KiB, without additional hard links or reparse points. Capture and video output go directly to the chosen folder. An interrupted write may leave an incomplete file.
- Review build scripts, workflow changes and dependencies before running code from contributors. See [MAINTAINING.md](MAINTAINING.md).
