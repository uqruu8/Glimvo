use super::*;
mod mp4;
pub use mp4::{hevc_available, probe, probed};
use std::{
    fs::File,
    io::{self, BufWriter, Write},
    sync::mpsc::Receiver,
    time::{Duration, Instant},
};
fn check_frame(w: u16, h: u16, gif: bool) -> io::Result<usize> {
    let (max_w, max_h) = if gif { (960, 720) } else { (1920, 1080) };
    if w == 0 || h == 0 || w > max_w || h > max_h {
        return Err(io::Error::other(tr!(TooLarge)));
    }
    Ok(usize::from(w) * usize::from(h))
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
    let side = |n: i32| {
        let scaled = (n as f64 * ratio).round() as u16;
        if gif {
            scaled.max(1)
        } else {
            scaled.max(16) & !1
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
            index = (index + 1).max((elapsed * u64::from(c.fps) + 500_000_000) / 1_000_000_000);
        };
        video.finish().map_err(|e| tr!(RecordError, e))?;
        return result;
    }
    let mut animation = c
        .create("gif", "gif")
        .and_then(|(file, _)| Animation::new(file, w, h))
        .map_err(|e| tr!(RecordError, e))?;
    let period = Duration::from_millis(100);
    let start = Instant::now();
    let mut failure = None;
    let mut previous = vec![];
    let mut pixels = vec![];
    let mut since = start;
    let mut next = start;
    loop {
        let now = Instant::now();
        index_pixels(surface.bytes(), &mut pixels);
        if previous != pixels {
            if !previous.is_empty() {
                animation
                    .frame(&previous, now - since)
                    .map_err(|e| tr!(RecordError, e))?
            }
            since = now;
            std::mem::swap(&mut previous, &mut pixels);
        }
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
        .frame(&previous, since.elapsed())
        .map_err(|e| tr!(RecordError, e))?;
    animation.finish().map_err(|e| tr!(RecordError, e))?;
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
        let mut gif =
            Animation::new(File::create_new(dir.join("sample.gif")).unwrap(), 320, 180).unwrap();
        for i in 0..12 {
            let data = [32, 128, i * 20, 0].repeat(320 * 180);

            gif.frame(&indexed(&data), Duration::from_millis(100))
                .unwrap()
        }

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
                } else if started_at.is_some_and(|t| t.elapsed() >= Duration::from_secs(2)) {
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
            assert!((d.width, d.height) == (640, 360) && d.frames >= fps as usize);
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
