use super::*;
use jpeg_encoder::{ColorType, Encoder};
use std::{
    fs::File,
    io::{self, BufWriter, Seek, SeekFrom, Write},
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};
const FPS: u32 = 12;
const LIMIT: u64 = 1_900_000_000;
fn check_frame(w: u16, h: u16, gif: bool) -> io::Result<usize> {
    let (max_w, max_h) = if gif { (960, 720) } else { (1920, 1080) };
    if w == 0 || h == 0 || w > max_w || h > max_h {
        return Err(io::Error::other(tr!(TooLarge)));
    }
    Ok(usize::from(w) * usize::from(h))
}
fn put(b: &mut Vec<u8>, v: u32) {
    b.extend(v.to_le_bytes())
}
fn header(w: u32, h: u32, n: u32, size: u32, rate: u32) -> Vec<u8> {
    let mut b = b"RIFF".to_vec();
    put(&mut b, 216 + size + 8 + n * 16);
    b.extend(b"AVI LIST");
    put(&mut b, 192);
    b.extend(b"hdrlavih");
    for v in [
        56,
        1_000_000_000 / rate,
        0,
        0,
        16,
        n,
        0,
        1,
        w * h * 4,
        w,
        h,
        0,
        0,
        0,
        0,
    ] {
        put(&mut b, v)
    }
    b.extend(b"LIST");
    put(&mut b, 116);
    b.extend(b"strlstrh");
    put(&mut b, 56);
    b.extend(b"vidsMJPG");
    for v in [
        0,
        0,
        0,
        1000,
        rate,
        0,
        n,
        w * h * 4,
        u32::MAX,
        0,
        0,
        w | (h << 16),
    ] {
        put(&mut b, v)
    }
    b.extend(b"strf");
    for v in [40, 40, w, h, 1 | (24 << 16)] {
        put(&mut b, v)
    }
    b.extend(b"MJPG");
    for v in [w * h * 3, 0, 0, 0, 0] {
        put(&mut b, v)
    }
    b.extend(b"LIST");
    put(&mut b, 4 + size);
    b.extend(b"movi");
    b
}
struct Avi<W: Write + Seek> {
    out: W,
    w: u16,
    h: u16,
    index: Vec<(u32, u32)>,
    size: u32,
    buf: Vec<u8>,
}
impl<W: Write + Seek> Avi<W> {
    fn new(mut out: W, w: u16, h: u16) -> io::Result<Self> {
        check_frame(w, h, false)?;
        out.write_all(&header(w.into(), h.into(), 0, 0, FPS * 1000))?;
        Ok(Self {
            out,
            w,
            h,
            index: vec![],
            size: 0,
            buf: vec![],
        })
    }
    fn frame(&mut self, data: &[u8]) -> io::Result<()> {
        if data.len() != check_frame(self.w, self.h, false)? * 4 {
            return Err(io::Error::other(tr!(Canvas)));
        }
        self.buf.clear();
        Encoder::new(&mut self.buf, 82)
            .encode(data, self.w, self.h, ColorType::Bgra)
            .map_err(io::Error::other)?;
        self.repeat()
    }
    fn repeat(&mut self) -> io::Result<()> {
        let len = u32::try_from(self.buf.len()).map_err(|_| io::Error::other(tr!(TooLarge)))?;
        let total = self
            .size
            .checked_add(len)
            .and_then(|n| n.checked_add(8 + len % 2))
            .ok_or(io::Error::other(tr!(TooLarge)))?;
        if self.index.len() >= 24000 || u64::from(total) > LIMIT + 32 * 1024 * 1024 {
            return Err(io::Error::other(tr!(Limit)));
        }
        self.out.write_all(b"00dc")?;
        self.out.write_all(&len.to_le_bytes())?;
        self.out.write_all(&self.buf)?;
        if len % 2 == 1 {
            self.out.write_all(&[0])?
        }
        self.index.push((self.size + 4, len));
        self.size = total;
        Ok(())
    }
    fn finish(mut self, elapsed: Duration) -> io::Result<()> {
        let n = self.index.len() as u32;
        self.out.write_all(b"idx1")?;
        self.out.write_all(&(16 * n).to_le_bytes())?;
        for (offset, len) in self.index {
            self.out.write_all(b"00dc")?;
            self.out.write_all(&16u32.to_le_bytes())?;
            self.out.write_all(&offset.to_le_bytes())?;
            self.out.write_all(&len.to_le_bytes())?;
        }
        let rate = (n as f64 * 1000. / elapsed.as_secs_f64())
            .round()
            .clamp(1., FPS as f64 * 1000.) as u32;
        self.out.seek(SeekFrom::Start(0))?;
        self.out
            .write_all(&header(self.w.into(), self.h.into(), n, self.size, rate))?;
        self.out.flush()
    }
}
fn palette() -> Vec<u8> {
    (0u16..256)
        .flat_map(|i| {
            [
                ((i >> 5) * 255 / 7) as u8,
                (((i >> 2) & 7) * 255 / 7) as u8,
                ((i & 3) * 85) as u8,
            ]
        })
        .collect()
}
fn index_pixels(data: &[u8], pixels: &mut Vec<u8>) {
    pixels.clear();
    pixels.extend(
        data.as_chunks::<4>()
            .0
            .iter()
            .map(|p| (p[2] & 224) | ((p[1] & 224) >> 3) | (p[0] >> 6)),
    );
}
#[cfg(test)]
fn indexed(data: &[u8]) -> Vec<u8> {
    let mut p = vec![];
    index_pixels(data, &mut p);
    p
}
struct Animation {
    out: gif::Encoder<BufWriter<File>>,
    w: u16,
    h: u16,
}
impl Animation {
    fn new(f: File, w: u16, h: u16) -> io::Result<Self> {
        check_frame(w, h, true)?;
        let mut out =
            gif::Encoder::new(BufWriter::new(f), w, h, &palette()).map_err(io::Error::other)?;
        out.set_repeat(gif::Repeat::Infinite)
            .map_err(io::Error::other)?;
        Ok(Self { out, w, h })
    }
    fn frame(&mut self, data: &[u8], elapsed: Duration) -> io::Result<()> {
        if data.len() != check_frame(self.w, self.h, true)? {
            return Err(io::Error::other(tr!(Canvas)));
        }
        let delay = ((elapsed.as_millis() + 5) / 10).clamp(2, 65535) as u16;
        self.out
            .write_frame(&gif::Frame {
                width: self.w,
                height: self.h,
                buffer: data.into(),
                delay,
                ..Default::default()
            })
            .map_err(io::Error::other)
    }
    fn finish(self) -> io::Result<()> {
        self.out.into_inner()?.flush()
    }
}
fn dimensions(r: Area, gif: bool) -> (u16, u16) {
    let ratio = if gif {
        (960. / r.w as f64).min(720. / r.h as f64)
    } else {
        (1920. / r.w as f64).min(1080. / r.h as f64)
    }
    .min(1.);
    let side = |n: i32| ((n as f64 * ratio).round() as u16).max(1);
    (side(r.w), side(r.h))
}
pub fn run(
    c: Config,
    r: Area,
    window: Option<screen::WindowRef>,
    gif: bool,
    stop: Receiver<()>,
) -> Result<(), String> {
    let (w, h) = dimensions(r, gif);
    unsafe {
        windows_sys::Win32::Graphics::Dwm::DwmFlush();
    }
    let mut capture = screen::WindowCapture::default();
    stream(c, (w, h), gif, stop, |surface| {
        let source = match window {
            Some(w) => capture.grab(w, surface)?,
            None if screen::desktop().clip(r) == Some(r) => {
                surface.grab(r)?;
                r
            }
            None => return Err(tr!(OutsideSelection).into()),
        };
        surface.pointer(source);
        Ok(())
    })
}
fn stream(
    c: Config,
    (w, h): (u16, u16),
    gif: bool,
    stop: Receiver<()>,
    mut grab: impl FnMut(&mut screen::Surface) -> Result<(), String>,
) -> Result<(), String> {
    let mut surface = screen::Surface::new(w.into(), h.into())?;
    grab(&mut surface)?;
    let ext = if gif { "gif" } else { "avi" };
    let (file, _) = c.create(ext, ext).map_err(|e| tr!(RecordError, e))?;
    let mut video = if gif {
        None
    } else {
        Some(
            Avi::new(
                BufWriter::new(file.try_clone().map_err(|e| tr!(RecordError, e))?),
                w,
                h,
            )
            .map_err(|e| tr!(RecordError, e))?,
        )
    };
    let mut animation = if gif {
        Some(Animation::new(file, w, h).map_err(|e| tr!(RecordError, e))?)
    } else {
        None
    };
    let period = Duration::from_secs_f64(1. / if gif { 10. } else { FPS as f64 });
    let start = Instant::now();
    let mut failure = None;
    let mut previous = vec![];
    let mut pixels = vec![];
    let mut since = start;
    let mut next = start;
    loop {
        let now = Instant::now();
        if let Some(v) = &mut video {
            if previous == surface.bytes() {
                v.repeat()
            } else {
                previous.clear();
                previous.extend_from_slice(surface.bytes());
                v.frame(&previous)
            }
            .map_err(|e| tr!(RecordError, e))?
        }
        if let Some(a) = &mut animation {
            index_pixels(surface.bytes(), &mut pixels);
            if previous != pixels {
                if !previous.is_empty() {
                    a.frame(&previous, now - since)
                        .map_err(|e| tr!(RecordError, e))?
                }
                since = now;
                std::mem::swap(&mut previous, &mut pixels);
            }
        }
        next = (next + period).max(Instant::now());
        let done = !matches!(
            stop.recv_timeout(next.saturating_duration_since(Instant::now())),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        );
        if done {
            break;
        }
        if video.as_ref().is_some_and(|v| v.size as u64 >= LIMIT)
            || start.elapsed().as_secs() >= if gif { 120 } else { 1800 }
        {
            failure = Some(tr!(Limit).into());
            break;
        }
        if let Err(e) = grab(&mut surface) {
            failure = Some(e);
            break;
        }
    }
    if let Some(v) = video {
        v.finish(start.elapsed()).map_err(|e| tr!(RecordError, e))?
    }
    if let Some(mut a) = animation {
        a.frame(&previous, since.elapsed())
            .map_err(|e| tr!(RecordError, e))?;
        a.finish().map_err(|e| tr!(RecordError, e))?
    }
    failure.map_or(Ok(()), Err)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_encoder() {
        assert!(check_frame(0, 5, true).is_err());
        assert!(check_frame(961, 720, true).is_err());
        assert!(check_frame(65535, 65535, false).is_err());
        let mut avi = Avi::new(std::io::Cursor::new(vec![]), 8, 8).unwrap();
        assert!(avi.frame(&[]).is_err());
        avi.size = u32::MAX;
        assert!(avi.repeat().is_err());
    }
    #[test]
    fn avi_layout() {
        let mut bytes = std::io::Cursor::new(vec![]);
        let mut avi = Avi::new(&mut bytes, 7, 9).unwrap();
        avi.frame(&[123; 252]).unwrap();
        avi.finish(Duration::from_millis(100)).unwrap();
        let b = bytes.into_inner();
        assert_eq!(&b[220..228], b"movi00dc");
        assert_eq!(
            u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize,
            b.len() - 8
        );
        assert_eq!(&b[b.len() - 24..b.len() - 20], b"idx1");
    }
    #[test]
    fn bounds() {
        assert_eq!(
            dimensions(Area::between((0, 0), (3840, 2160)), true),
            (960, 540)
        );
        assert_eq!(
            dimensions(Area::between((0, 0), (200, 90)), false),
            (200, 90)
        )
    }
    #[test]
    fn colors() {
        assert_eq!(indexed(&[0, 0, 255, 0, 255, 255, 255, 0]), [224, 255]);
        assert_eq!(palette().len(), 768)
    }
    #[test]
    #[ignore = "writes synthetic codec fixtures under project tmp"]
    fn fixtures() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tmp")
            .join(format!(
                "fixtures-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_millis()
            ));
        std::fs::create_dir_all(&dir).unwrap();
        let mut avi =
            Avi::new(File::create_new(dir.join("sample.avi")).unwrap(), 320, 180).unwrap();
        let mut gif =
            Animation::new(File::create_new(dir.join("sample.gif")).unwrap(), 320, 180).unwrap();
        for i in 0..12 {
            let data = [32, 128, i * 20, 0].repeat(320 * 180);
            avi.frame(&data).unwrap();
            gif.frame(&indexed(&data), Duration::from_millis(100))
                .unwrap()
        }
        avi.finish(Duration::from_secs(1)).unwrap();
        gif.finish().unwrap();
        for is_gif in [true, false] {
            let c = Config {
                dir: dir.clone(),
                pattern: "stream".into(),
                ..Default::default()
            };
            let (tx, rx) = std::sync::mpsc::channel();
            let mut count = 0;
            stream(c, (320, 180), is_gif, rx, |surface| {
                count += 1;
                if count == 8 {
                    tx.send(()).unwrap()
                }
                let color = if count <= 4 { 0 } else { 255 };
                surface.load(&Shot {
                    w: 320,
                    h: 180,
                    data: [0, 0, color, 0].repeat(320 * 180),
                })
            })
            .unwrap();
            assert_eq!(count, 8);
            let interrupted = Config {
                dir: dir.clone(),
                pattern: "interrupted".into(),
                ..Default::default()
            };
            let (_sender, rx) = std::sync::mpsc::channel();
            let mut frames = 0;
            let result = stream(interrupted, (64, 48), is_gif, rx, |s| {
                frames += 1;
                if frames == 4 {
                    return Err("test interruption".into());
                }
                s.load(&Shot {
                    w: 64,
                    h: 48,
                    data: [0, frames * 60, 55, 0].repeat(64 * 48),
                })
            });
            assert_eq!(result.unwrap_err(), "test interruption");
        }
        let mut decoder = gif::DecodeOptions::new()
            .read_info(File::open(dir.join("stream.gif")).unwrap())
            .unwrap();
        let mut frames = 0;
        while decoder.read_next_frame().unwrap().is_some() {
            frames += 1
        }
        assert_eq!(frames, 2);
    }
}
