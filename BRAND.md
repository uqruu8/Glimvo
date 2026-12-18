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

The palette lives in `src/theme.rs`. Native Windows menus, dialogs, title bars and some control edges follow system styling. Black redaction and yellow highlighting are functional annotation colors.

## Assets and ownership

- `assets/Glimvo.svg` is the editable reference. `tools/icon.rs` rasterizes the equivalent geometry with 8x8 sampling and emits the PNG and both ICOs. Run `cargo run --example icon` after changing the generator.
- The primary ICO contains 16, 24, 32, 48, 64, 128 and 256 px images. The EXE's first icon group is resource 101. Group 102 is the recording indicator.
- `assets/windows.rc` carries version and owner metadata. The build script fills its version fields from Cargo.toml. The Windows SDK resource compiler runs during builds only.
- Copyright (c) 2026 uqruu8. A brief product-name search found no obvious collision with a major Windows capture application. This was not a trademark clearance.
