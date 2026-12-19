# Glimvo

Glimvo combines the idea of a **glimpse** with **motion**. One name covers a single frame and a short recording. Use the same Latin spelling in English and Arabic. The working directory retains its original name.

## Mark

A violet G doubles as an open capture frame. A white diamond marks the instant of exposure. The rounded tile holds the outline together at small sizes. A rose stop square replaces the mark during recording.

| Token | Hex | Use |
| --- | --- | --- |
| Base | #171420 | Windows and icon tile |
| Surface | #29243B | Inputs, canvas surround, tool buttons and selection labels |
| Accent | #AE97FF | Selection, outline tools, primary action and selected tool |
| Ink | #F7F5FF | Text and flash |
| Pressed | #51436E | Active button press |
| Recording | #FF6880 | Stop indicator |

The palette lives in `src/ui/theme.rs`. Native Windows menus, dialogs, title bars and some control edges follow system styling. Black redaction and yellow highlighting are functional annotation colors.

## Settings accents

Settings uses separate fill and text colors in `src/settings/paint.rs`. The tests check a minimum contrast of 4.5 to 1 for text and checkmarks and 3 to 1 for swatches against the card.

| Accent | Dark fill | Dark text | Light fill | Light text |
| --- | --- | --- | --- | --- |
| Glimvo violet | #AE97FF | #BDAAFF | #6E4BCC | #6034B5 |
| Ocean blue | #83B7F7 | #93C4FF | #2264AE | #164E94 |
| Teal | #73CBB6 | #82D4C0 | #117364 | #125F55 |
| Warm amber | #EDB66E | #F4C181 | #98570D | #804908 |
| Soft rose | #EC99B6 | #F7A4C0 | #AA3965 | #942953 |
| Deep crimson | #C63851 | #FF98A9 | #A3213B | #911D34 |

Dark mode uses #171420 on solid buttons, except for white on crimson. Light mode uses white on all six fills. System mode follows the Windows app theme.

## Assets and ownership

- `assets/Glimvo.svg` is the editable reference. `tools/icon.rs` rasterizes the equivalent geometry with 8x8 sampling and emits the PNG and both ICOs. Run `cargo run --example icon` after changing the generator.
- The primary ICO contains 16, 24, 32, 48, 64, 128 and 256 px images. The EXE's first icon group is resource 101. Group 102 is the recording indicator.
- `assets/windows.rc` carries version and owner metadata. The build script fills its version fields from Cargo.toml. The Windows SDK resource compiler runs during builds only.
- Copyright (c) 2026 uqruu8. A brief product-name search found no obvious collision with a major Windows capture application. This was not a trademark clearance.
