# Security policy

The latest release and the current development branch receive fixes. Include your exact version, Windows build, affected feature, expected behavior and observed impact.

Use the repository's **Security → Report a vulnerability** option if enabled. Otherwise ask uqruu8 for a private channel without posting details. Keep sensitive material out of issues, pull requests, logs and CI artifacts. Use synthetic examples and wait for coordinated disclosure.

## Capture privacy

- Enable **Edit first** before capturing sensitive material. Redact overwrites covered image pixels and clears editor history. It cannot recall previous exports, pins, clipboard entries or backups. Pixelation is cosmetic.
- Window capture and recording ask the selected window to render its contents. If that fails or the result looks blank, Glimvo captures the visible area instead. Other windows and notifications may appear. Check the result before sharing.
- Copied images can appear in Windows clipboard history (`Win+V`) by default. Glimvo uses [Windows clipboard formats](https://learn.microsoft.com/en-us/windows/win32/dataxchg/clipboard-formats) to request that Windows exclude redacted images from history and all captures from cloud sync. Turn off **Clipboard history** in **Settings → Capture** to exclude all captures from history. Other apps can still read the current clipboard. Turn off **Copy to clipboard** to avoid copying captures.
- Choose a trusted folder on a local drive. Drive letters can map to shares, links can redirect folders, and synchronization is controlled by Windows and other applications.
- Keep `glimvo.ini` beside the executable in a trusted writable directory. It must be a regular UTF-8 file no larger than 16 KiB, without additional hard links or reparse points. Capture and video output go directly to the chosen folder. An interrupted write may leave an incomplete file.
- Review build scripts, workflow changes and dependencies before running code from contributors. See [MAINTAINING.md](docs/MAINTAINING.md).
