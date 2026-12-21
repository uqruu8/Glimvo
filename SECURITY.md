# Security policy

The latest release and the current development branch receive fixes. Include your exact version, Windows build, affected feature, expected behavior and observed impact.

Use the repository's **Security → Report a vulnerability** option if enabled. Otherwise ask uqruu8 for a private channel without posting details. Keep sensitive material out of issues, pull requests, logs and CI artifacts. Use synthetic examples and wait for coordinated disclosure.

## Manual update checks

Only **Check for updates** in the tray menu sends an HTTPS request to the [GitHub releases API](https://api.github.com/repos/uqruu8/Glimvo/releases/latest). GitHub receives the app version in the user agent and sees the connection's IP address. Glimvo sends no captures or settings. It compares the release tag locally, ignores links in the response and opens a fixed GitHub page only with your consent. It never downloads or runs an update.

## Capture privacy

- Enable **Edit first** before capturing sensitive material. Redact overwrites covered image pixels and clears editor history. It cannot recall previous exports, pins, clipboard entries or backups. Pixelation is cosmetic.
- Window capture and recording ask the selected window to render its contents. If that fails or the result looks blank, Glimvo captures the visible area instead. Other windows and notifications may appear. Glimvo opens fallback screenshots for review before export. Check recordings before sharing.
- Copied images can appear in Windows clipboard history (`Win+V`) by default. Glimvo uses [Windows clipboard formats](https://learn.microsoft.com/en-us/windows/win32/dataxchg/clipboard-formats) to request that Windows exclude redacted images from history and all captures from cloud sync. Turn off **Allow clipboard history** in **Settings → Privacy** to exclude all captures from history. Other apps can still read the current clipboard. Turn off **Copy to clipboard automatically** to copy only when you choose **Copy** in the preview.
- Choose a trusted folder on a local drive. Drive letters can map to shares, links can redirect folders, and synchronization is controlled by Windows and other applications.
- Keep `glimvo.ini` and its backup `glimvo.ini.bak` in a trusted writable directory beside the executable. Both must be regular UTF-8 files no larger than 16 KiB, without additional hard links or reparse points. The backup can contain the previous capture folder and shortcuts. Glimvo reads it only if the main file cannot be parsed.
- Capture and video output go directly to the chosen folder. An interrupted write may leave an incomplete file.
- Review build scripts, workflow changes and dependencies before running code from contributors. See [MAINTAINING.md](docs/MAINTAINING.md).
