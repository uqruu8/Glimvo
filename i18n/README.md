# Translating Glimvo

Glimvo embeds UTF-8 catalogs at build time. The app does no language file I/O at startup. English is the default. Selecting a language in Settings immediately refreshes controls and saves the language preference.

## Add a language

1. Copy `en.txt` to a new file such as `fr.txt`. Translate the values after the first equals sign. Keep the keys unchanged.
2. Add one line to `languages.txt`, for example `fr=Français=ltr`. Use an alphanumeric code with optional hyphen-separated parts, the native language name and either `ltr` or `rtl`. Keep English first.
3. Rebuild and test. A missing entry falls back to English. Omit unfinished lines rather than leaving empty values.

Keep `{}` for the runtime value and `\n` for a line break. Preserve filename tokens such as `{date}` and Latin shortcut names. Lines starting with # are comments. Avoid long labels and unescaped Windows menu mnemonics. Arabic uses directional marks around mixed-language fragments. Keep text in logical order.

## Add UI text

Define a PascalCase key in English and Arabic, then call `tr!(KeyName)` or `tr!(KeyName, value)`. The build script checks duplicates, unknown keys and placeholder counts. The parity test requires every English entry in Arabic. Unknown language codes resolve to English.

Run `cargo test`. To inspect off-screen controls, set `$env:GLIMVO_PREVIEWS='1'` and run `cargo test --bin glimvo native_controls`. The test writes preview PNGs to the project tmp folder using a synthetic folder path. Do not publish personal paths.

The settings panel mirrors control positions and reads Arabic right to left. Paths, templates and hotkey inputs remain left to right. Screen coordinates, images and annotation direction are never mirrored. Windows controls use Segoe UI, GDI text layout and system font fallback. OS or codec details appended to translated errors can appear in another language.
