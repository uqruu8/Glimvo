use super::*;
mod mp4;
mod quant;
pub use mp4::{hevc_available, probe, probed};
use std::{
    io::{self, BufWriter, Write},
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};
fn changes(previous: &[u8], data: &[u8], w: u16, h: u16) -> Option<(u16, u16, u16, u16)> {
    if previous.is_empty() {
        return Some((0, 0, w, h));
    }
    let (mut left, mut top, mut right, mut bottom) = (w, h, 0, 0);
    let stride = usize::from(w) * 4;
    let rows = previous.chunks_exact(stride).zip(data.chunks_exact(stride));
    for (y, (a, b)) in rows.enumerate() {
        if a == b {
            continue;
        }
        let mut pairs = a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0);
        let changed = |(p, q): (&[u8; 4], &[u8; 4])| p[..3] != q[..3];
        let Some(x) = pairs.clone().position(changed) else {
            continue;
        };
        left = left.min(x as u16);
        right = right.max(pairs.rposition(changed).unwrap() as u16 + 1);
        top = top.min(y as u16);
        bottom = y as u16 + 1;
    }
    (left < right).then(|| (left, top, right - left, bottom - top))
}
struct Animation<W: Write> {
    out: gif::Encoder<BufWriter<W>>,
    w: u16,
    h: u16,
    quant: quant::Quantizer,
    previous: Vec<u8>,
    frame: gif::Frame<'static>,
    since: Duration,
}
impl<W: Write> Animation<W> {
    fn new(f: W, w: u16, h: u16) -> io::Result<Self> {
        if !(1..=960).contains(&w) || !(1..=720).contains(&h) {
            return Err(io::Error::other(tr!(TooLarge)));
        }
        let mut out = gif::Encoder::new(BufWriter::new(f), w, h, &[]).map_err(io::Error::other)?;
        out.set_repeat(gif::Repeat::Infinite)
            .map_err(io::Error::other)?;
        Ok(Self {
            out,
            w,
            h,
            quant: quant::Quantizer::new(),
            previous: vec![],
            frame: gif::Frame::default(),
            since: Duration::ZERO,
        })
    }
    fn push(&mut self, data: &[u8], now: Duration) -> io::Result<()> {
        if data.len() != usize::from(self.w) * usize::from(self.h) * 4 {
            return Err(io::Error::other(tr!(Canvas)));
        }
        let Some((left, top, width, height)) = changes(&self.previous, data, self.w, self.h) else {
            return Ok(());
        };
        if !self.previous.is_empty() {
            self.write_frame(now)?;
        }
        self.previous.clear();
        self.previous.extend_from_slice(data);
        let frame = &mut self.frame;
        frame.left = left;
        frame.top = top;
        frame.width = width;
        frame.height = height;
        self.since = now;
        Ok(())
    }
    fn write_frame(&mut self, now: Duration) -> io::Result<()> {
        let frame = &mut self.frame;
        let stride = usize::from(self.w) * 4;
        let row = usize::from(frame.width) * 4;
        let height = usize::from(frame.height);
        let offset = usize::from(frame.top) * stride + usize::from(frame.left) * 4;
        let data = &mut self.previous[offset..];
        if row != stride {
            for y in 1..height {
                let src = y * stride;
                data.copy_within(src..src + row, y * row);
            }
        }
        self.quant.index(
            &data[..row * height],
            frame.buffer.to_mut(),
            frame.palette.get_or_insert_with(Vec::new),
        );
        let elapsed = now - self.since;
        frame.delay = ((elapsed.as_millis() + 5) / 10).clamp(2, 65535) as u16;
        self.out.write_frame(frame).map_err(io::Error::other)
    }
    fn finish(mut self, now: Duration) -> io::Result<()> {
        self.write_frame(now)?;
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
    let side = |n: i32| {
        let scaled = (n as f64 * ratio).round() as u16;
        if gif {
            scaled.max(1)
        } else {
            scaled.max(mp4::MIN_SIDE) & !1
        }
    };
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
    let cursor = c.cursor;
    stream(c, (w, h), gif, stop, |surface| {
        let source = match window {
            Some(w) => capture.grab(w, surface)?,
            None if screen::desktop().clip(r) == Some(r) => {
                surface.grab(r)?;
                r
            }
            None => return Err(tr!(OutsideSelection).into()),
        };
        if cursor {
            surface.pointer(source);
        }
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
    if !gif {
        struct Pacer(windows_sys::Win32::Foundation::HANDLE);
        impl Pacer {
            fn new() -> Self {
                use windows_sys::Win32::System::Threading::{
                    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW,
                    TIMER_MODIFY_STATE,
                };
                const SYNCHRONIZE: u32 = 0x0010_0000;
                let h = unsafe {
                    CreateWaitableTimerExW(
                        std::ptr::null(),
                        std::ptr::null(),
                        CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                        SYNCHRONIZE | TIMER_MODIFY_STATE,
                    )
                };
                Self(h)
            }
            fn wait(&self, stop: &Receiver<()>, d: Duration) -> bool {
                if !self.0.is_null() && !d.is_zero() {
                    use windows_sys::Win32::System::Threading::{
                        INFINITE, SetWaitableTimer, WaitForSingleObject,
                    };
                    let due = -((d.as_nanos() / 100).max(1) as i64);
                    unsafe {
                        if SetWaitableTimer(self.0, &due, 0, None, std::ptr::null(), 0) != 0 {
                            WaitForSingleObject(self.0, INFINITE);
                            return !matches!(
                                stop.try_recv(),
                                Err(std::sync::mpsc::TryRecvError::Empty)
                            );
                        }
                    }
                }
                !matches!(
                    stop.recv_timeout(d),
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout)
                )
            }
        }
        impl Drop for Pacer {
            fn drop(&mut self) {
                if !self.0.is_null() {
                    unsafe {
                        windows_sys::Win32::Foundation::CloseHandle(self.0);
                    }
                }
            }
        }

        let video = mp4::Video::new(&c, w, h)?;
        let pacer = Pacer::new();
        let start = Instant::now();
        let mut index = 0;
        #[cfg(test)]
        let mut skipped = 0;
        let result = loop {
            if let Err(e) = video.write(surface.bytes(), index) {
                break Err(tr!(RecordError, e));
            }
            let next = Duration::from_nanos((index + 1) * 1_000_000_000 / u64::from(c.fps));
            if pacer.wait(&stop, next.saturating_sub(start.elapsed())) {
                break Ok(());
            }
            if start.elapsed().as_secs() >= 1800 {
                break Err(tr!(Limit).into());
            }
            if let Err(e) = grab(&mut surface) {
                break Err(e);
            }
            let elapsed = start.elapsed().as_nanos() as u64;
            let target = (elapsed * u64::from(c.fps) + 500_000_000) / 1_000_000_000;
            #[cfg(test)]
            {
                skipped += target.saturating_sub(index + 1);
            }
            index = (index + 1).max(target);
        };
        video.finish().map_err(|e| tr!(RecordError, e))?;
        #[cfg(test)]
        println!(
            "{} fps, {} scheduled frames, {skipped} skipped",
            c.fps,
            index + 1
        );
        return result;
    }
    let mut animation = c
        .create("gif", "gif")
        .and_then(|(file, _)| Animation::new(file, w, h))
        .map_err(|e| tr!(RecordError, e))?;
    let period = Duration::from_millis(100);
    let start = Instant::now();
    let mut failure = None;
    let mut next = start;
    loop {
        animation
            .push(surface.bytes(), start.elapsed())
            .map_err(|e| tr!(RecordError, e))?;
        next = (next + period).max(Instant::now());
        let done = !matches!(
            stop.recv_timeout(next.saturating_duration_since(Instant::now())),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        );
        if done {
            break;
        }
        if start.elapsed().as_secs() >= 120 {
            failure = Some(tr!(Limit).into());
            break;
        }
        if let Err(e) = grab(&mut surface) {
            failure = Some(e);
            break;
        }
    }
    animation
        .finish(start.elapsed())
        .map_err(|e| tr!(RecordError, e))?;
    failure.map_or(Ok(()), Err)
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    #[test]
    fn bounded_encoder() {
        for (w, h) in [(0, 5), (1, 0), (961, 720), (960, 721), (u16::MAX, u16::MAX)] {
            assert!(Animation::new(Vec::new(), w, h).is_err());
        }
        let mut gif = Animation::new(Vec::new(), 960, 720).unwrap();
        assert!(gif.push(&[0; 4], Duration::ZERO).is_err());
    }
    #[test]
    fn video_chroma_alignment() {
        assert_eq!(
            dimensions(Area::between((0, 0), (139, 47)), false),
            (138, 46)
        );
        assert_eq!(
            dimensions(Area::between((0, 0), (3839, 2161)), false),
            (1918, 1080)
        );
    }
    #[test]
    fn small_and_extreme_selections() {
        for (w, h, expected) in [
            (1, 1, (34, 34)),
            (32, 139, (34, 138)),
            (32767, 1, (1920, 34)),
            (1, 32767, (34, 1080)),
            (15360, 8640, (1920, 1080)),
        ] {
            assert_eq!(dimensions(Area::between((0, 0), (w, h)), false), expected);
        }
        assert_eq!(dimensions(Area::between((0, 0), (1, 1)), true), (1, 1));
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
    fn gif_gradient() {
        let mut data = Vec::new();
        for v in 0..=255u8 {
            data.extend_from_slice(&[v, v, v, 0]);
        }
        let mut bytes = Vec::new();
        let mut gif = Animation::new(&mut bytes, 256, 1).unwrap();
        gif.push(&data, Duration::ZERO).unwrap();
        gif.finish(Duration::from_millis(100)).unwrap();

        let mut options = gif::DecodeOptions::new();
        options.set_color_output(gif::ColorOutput::RGBA);
        let mut decoder = options.read_info(bytes.as_slice()).unwrap();
        let frame = decoder.read_next_frame().unwrap().unwrap();
        assert_eq!(frame.buffer.len(), 256 * 4);
        for (v, p) in (0..=255u8).zip(frame.buffer.as_chunks::<4>().0) {
            assert_eq!(p, &[v, v, v, 255]);
        }
    }
    #[test]
    fn gif_changed_regions_and_delays() {
        let mut bytes = Vec::new();
        let mut gif = Animation::new(&mut bytes, 5, 4).unwrap();
        let mut data = [[10, 20, 30, 0]; 20];
        gif.push(data.as_flattened(), Duration::ZERO).unwrap();
        data[0][3] = 255;
        gif.push(data.as_flattened(), Duration::from_millis(100))
            .unwrap();
        data[7] = [0, 0, 255, 0];
        data[13] = [255, 0, 0, 0];
        gif.push(data.as_flattened(), Duration::from_millis(300))
            .unwrap();
        data[19] = [0, 255, 0, 0];
        gif.push(data.as_flattened(), Duration::from_millis(500))
            .unwrap();
        gif.finish(Duration::from_millis(600)).unwrap();

        let mut options = gif::DecodeOptions::new();
        options.set_color_output(gif::ColorOutput::RGBA);
        let mut decoder = options.read_info(bytes.as_slice()).unwrap();
        let mut pixels = [[0u8; 4]; 20];
        for expected in [(0, 0, 5, 4, 30), (2, 1, 2, 2, 20), (4, 3, 1, 1, 10)] {
            let f = decoder.read_next_frame().unwrap().unwrap();
            assert_eq!((f.left, f.top, f.width, f.height, f.delay), expected);
            assert_eq!(f.dispose, gif::DisposalMethod::Keep);
            let width = usize::from(f.width);
            for (y, row) in f.buffer.as_chunks::<4>().0.chunks_exact(width).enumerate() {
                let at = (usize::from(f.top) + y) * 5 + usize::from(f.left);
                pixels[at..at + width].copy_from_slice(row);
            }
        }
        assert!(decoder.read_next_frame().unwrap().is_none());
        for (p, src) in pixels.iter().zip(data) {
            assert_eq!(p, &[src[2], src[1], src[0], 255]);
        }
    }
    #[test]
    fn identical_frames_compare_equal() {
        assert_eq!(changes(&[1, 2, 3, 0], &[1, 2, 3, 9], 1, 1), None);
        assert_eq!(
            changes(&[1, 2, 3, 0], &[1, 2, 4, 0], 1, 1),
            Some((0, 0, 1, 1))
        );
        assert_eq!(changes(&[], &[1, 2, 3, 0], 1, 1), Some((0, 0, 1, 1)));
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
        let mut gif =
            Animation::new(File::create_new(dir.join("sample.gif")).unwrap(), 320, 180).unwrap();
        for i in 0..12 {
            let data = [32, 128, i * 20, 0].repeat(320 * 180);

            gif.push(&data, Duration::from_millis(u64::from(i) * 100))
                .unwrap()
        }

        gif.finish(Duration::from_millis(1200)).unwrap();
        let tiny = Config {
            dir: dir.clone(),
            pattern: "tiny".into(),
            ..Default::default()
        };
        let (w, h) = dimensions(Area::between((0, 0), (1, 1)), false);
        let video = mp4::Video::new(&tiny, w, h).unwrap();
        let data = [10, 20, 30, 0].repeat(usize::from(w) * usize::from(h));
        video.write(&data, 0).unwrap();
        video.write(&data, 1).unwrap();
        video.finish().unwrap();
        let d = mp4::verify_mp4(&dir.join("tiny.mp4")).unwrap();
        assert_eq!((d.width, d.height, d.frames), (w.into(), h.into(), 2));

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
                    redacted: false,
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
                    redacted: false,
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
        let d = mp4::verify_mp4(&dir.join("stream.mp4")).unwrap();
        assert_eq!((d.width, d.height, d.frames), (320, 180, 8));
        assert!(
            d.pixels[0][2] < 25 && d.pixels[7][2] > 220,
            "{:?}",
            d.pixels
        );
        let d = mp4::verify_mp4(&dir.join("interrupted.mp4")).unwrap();
        assert_eq!((d.width, d.height, d.frames), (64, 48, 3));

        let c60 = Config {
            dir: dir.clone(),
            pattern: "stream60".into(),
            fps: 60,
            ..Default::default()
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let mut count = 0;
        stream(c60, (320, 180), false, rx, |surface| {
            count += 1;
            if count == 12 {
                tx.send(()).unwrap()
            }
            surface.load(&Shot {
                redacted: false,
                w: 320,
                h: 180,
                data: [0, 200, 0, 0].repeat(320 * 180),
            })
        })
        .unwrap();
        assert_eq!(count, 12);
        let d = mp4::verify_mp4(&dir.join("stream60.mp4")).unwrap();
        assert_eq!((d.width, d.height), (320, 180));
        assert!(
            d.frames >= 12,
            "expected >= 12 frames at 60 FPS, got {}",
            d.frames
        );
        assert!(d.pixels[0][1] > 180, "{:?}", d.pixels);

        mp4::probe();
        println!("HEVC encoder available: {}", mp4::hevc_available());
        let chevc = Config {
            dir: dir.clone(),
            pattern: "hevc".into(),
            hevc: true,
            ..Default::default()
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let mut count = 0;
        stream(chevc, (160, 120), false, rx, |surface| {
            count += 1;
            if count == 6 {
                tx.send(()).unwrap()
            }
            surface.load(&Shot {
                redacted: false,
                w: 160,
                h: 120,
                data: [220, 40, 20, 0].repeat(160 * 120),
            })
        })
        .unwrap();
        let d = mp4::verify_mp4(&dir.join("hevc.mp4")).unwrap();
        assert_eq!((d.width, d.height), (160, 120));
        assert!(
            d.frames >= 6,
            "expected >= 6 frames for HEVC/fallback, got {}",
            d.frames
        );

        let duration = if std::env::var_os("GLIMVO_LONG_RECORDING_TEST").is_some() {
            30
        } else {
            2
        };
        for fps in [30u32, 60] {
            let name = format!("timed_{fps}");
            let cfg = Config {
                dir: dir.clone(),
                pattern: name.clone(),
                fps,
                ..Default::default()
            };
            let (tx, rx) = std::sync::mpsc::channel();
            let mut frames_written = 0u64;
            let mut started_at = None;
            let mut data = [40, 90, 180, 0].repeat(640 * 360);
            stream(cfg, (640, 360), false, rx, |surface| {
                frames_written += 1;
                if frames_written == 2 {
                    started_at = Some(Instant::now());
                } else if started_at.is_some_and(|t| t.elapsed() >= Duration::from_secs(duration)) {
                    let _ = tx.send(());
                }
                let x = ((frames_written as usize * 17) % 600) * 4;
                for y in 0..360 {
                    let row = y * 640 * 4;
                    data[row + x..row + x + 16].fill(255);
                }
                surface.load(&Shot {
                    redacted: false,
                    w: 640,
                    h: 360,
                    data: data.clone(),
                })
            })
            .unwrap();
            let wall = started_at.unwrap().elapsed();
            let p = dir.join(format!("{name}.mp4"));
            let bytes = std::fs::metadata(&p).unwrap().len();
            let d = mp4::verify_mp4(&p).unwrap();
            assert_eq!((d.width, d.height), (640, 360));
            assert!(d.frames >= fps as usize);
            assert!(d.last_ts >= (duration as i64 - 1) * 10_000_000);
            println!(
                "timed {fps}fps: rec={:.2}s grabbed={frames_written} decoded={} last_ts={:.3}s size={bytes} B ({}x{})",
                wall.as_secs_f64(),
                d.frames,
                d.last_ts as f64 / 10_000_000.,
                d.width,
                d.height,
            );
        }
    }
}
