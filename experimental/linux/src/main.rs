use std::{
    error::Error,
    fs::OpenOptions,
    io::{BufWriter, Write},
    os::unix::fs::OpenOptionsExt,
};
use x11rb::{
    connection::Connection,
    protocol::xproto::{ConnectionExt, ImageFormat, ImageOrder, VisualClass},
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn size(width: u16, height: u16) -> Result<usize> {
    let pixels = usize::from(width) * usize::from(height);
    if !(1..=16_777_216).contains(&pixels) {
        return Err("Unsupported screen size".into());
    }
    Ok(pixels * 4)
}

fn encode(out: impl Write, width: u16, height: u16, pixels: &[u8]) -> Result<()> {
    if pixels.len() != size(width, height)? {
        return Err("Unexpected X11 row layout".into());
    }
    let mut encoder = png::Encoder::new(out, width.into(), height.into());
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header()?;
    let mut stream = writer.stream_writer()?;
    let mut row = Vec::with_capacity(usize::from(width) * 3);
    for scanline in pixels.chunks_exact(usize::from(width) * 4) {
        row.clear();
        for [b, g, r, _] in scanline.as_chunks::<4>().0 {
            row.extend_from_slice(&[*r, *g, *b]);
        }
        stream.write_all(&row)?;
    }
    stream.finish()?;
    writer.finish()?;
    Ok(())
}

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let (Some(path), None) = (args.next(), args.next()) else {
        return Err("Usage: glimvo-x11 <new-file.png>".into());
    };
    if std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE").as_deref() == Ok("wayland")
    {
        return Err("Wayland capture is not implemented".into());
    }
    let display = std::env::var("DISPLAY")?;
    if !display.starts_with(':') {
        return Err("Only local X11 displays are supported".into());
    }
    let (conn, index) = x11rb::connect(Some(&display))?;
    let setup = conn.setup();
    let screen = &setup.roots[index];
    let visual = screen
        .allowed_depths
        .iter()
        .flat_map(|d| &d.visuals)
        .find(|v| v.visual_id == screen.root_visual)
        .ok_or("Missing root visual")?;
    if setup.image_byte_order != ImageOrder::LSB_FIRST
        || screen.root_depth != 24
        || !setup
            .pixmap_formats
            .iter()
            .any(|f| f.depth == 24 && f.bits_per_pixel == 32)
        || visual.class != VisualClass::TRUE_COLOR
        || (visual.red_mask, visual.green_mask, visual.blue_mask) != (0xff0000, 0xff00, 0xff)
    {
        return Err("Expected 24-bit TrueColor with little-endian BGRX storage".into());
    }
    let root = screen.root;
    let geometry = conn.get_geometry(root)?.reply()?;
    let (w, h) = (geometry.width, geometry.height);
    let len = size(w, h)?;
    let image = conn
        .get_image(ImageFormat::Z_PIXMAP, root, 0, 0, w, h, u32::MAX)?
        .reply()?;
    if image.depth != screen.root_depth
        || image.visual != screen.root_visual
        || image.data.len() != len
    {
        return Err("X11 image layout changed".into());
    }
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    let mut out = BufWriter::new(file);
    encode(&mut out, w, h, &image.data)?;
    out.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_empty_large_or_truncated_frames() {
        assert!(size(0, 10).is_err());
        assert!(size(u16::MAX, u16::MAX).is_err());
        assert!(encode(Vec::new(), 1, 2, &[0; 7]).is_err());
    }
    #[test]
    fn bgrx_rows_stay_in_order() {
        let mut bytes = Vec::new();
        encode(&mut bytes, 1, 2, &[1, 2, 3, 0, 4, 5, 6, 255]).unwrap();
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        let mut rgb = [0; 6];
        decoder.next_frame(&mut rgb).unwrap();
        assert_eq!(rgb, [3, 2, 1, 6, 5, 4]);
    }
}
