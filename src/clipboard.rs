use super::*;
use std::sync::atomic::{AtomicU64, Ordering};
use windows_sys::Win32::{
    System::{
        DataExchange::*,
        Memory::*,
        Ole::{CF_DIB, CF_DIBV5},
    },
    UI::ColorSystem::LCS_sRGB,
};

static LATEST: AtomicU64 = AtomicU64::new(0);
const EXTRA_FORMAT_LIMIT: usize = 64 * 1024 * 1024;
const PRIVATE: [*const u16; 2] = [
    windows_sys::w!("CanIncludeInClipboardHistory"),
    windows_sys::w!("CanUploadToCloudClipboard"),
];

pub fn reserve() -> u64 {
    LATEST.fetch_add(1, Ordering::Relaxed).wrapping_add(1)
}

pub fn png(shot: &Shot) -> Option<Vec<u8>> {
    if shot.data.len() > EXTRA_FORMAT_LIMIT {
        return None;
    }
    let mut bytes = Vec::new();
    shot.png(&mut bytes).ok()?;
    Some(bytes)
}

struct Block(HGLOBAL);
impl Drop for Block {
    fn drop(&mut self) {
        unsafe {
            GlobalFree(self.0);
        }
    }
}
impl Block {
    fn new(len: usize, fill: impl FnOnce(&mut [u8])) -> Result<Self, String> {
        unsafe {
            let handle = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, len);
            if handle.is_null() {
                return Err(tr!(ClipboardMemory).into());
            }
            let block = Self(handle);
            let ptr = GlobalLock(handle);
            if ptr.is_null() {
                return Err(tr!(ClipboardMemory).into());
            }
            fill(std::slice::from_raw_parts_mut(ptr.cast(), len));
            GlobalUnlock(handle);
            Ok(block)
        }
    }
    fn publish(self, format: u32) -> Result<(), String> {
        if unsafe { SetClipboardData(format, self.0) }.is_null() {
            return Err(tr!(ClipboardBusy).into());
        }
        std::mem::forget(self);
        Ok(())
    }
}

fn dib(s: &Shot, v5: bool) -> Result<Block, String> {
    if !s.valid() {
        return Err(tr!(Canvas).into());
    }
    let n = if v5 {
        size_of::<BITMAPV5HEADER>()
    } else {
        size_of::<BITMAPINFOHEADER>()
    };
    let row = s.w as usize * 4;
    let stride = if v5 {
        row
    } else {
        (s.w as usize * 3).next_multiple_of(4)
    };
    let size = stride * s.h as usize;
    Block::new(n + size, |bytes| {
        if v5 {
            let header = BITMAPV5HEADER {
                bV5Size: n as _,
                bV5Width: s.w,
                bV5Height: s.h,
                bV5Planes: 1,
                bV5BitCount: 32,
                bV5Compression: BI_BITFIELDS,
                bV5SizeImage: size as _,
                bV5RedMask: 0x00ff0000,
                bV5GreenMask: 0x0000ff00,
                bV5BlueMask: 0x000000ff,
                bV5AlphaMask: 0xff000000,
                bV5CSType: LCS_sRGB as _,
                bV5Intent: LCS_GM_IMAGES as _,
                ..Default::default()
            };
            unsafe {
                bytes
                    .as_mut_ptr()
                    .cast::<BITMAPV5HEADER>()
                    .write_unaligned(header);
            }
        } else {
            let header = BITMAPINFOHEADER {
                biSize: n as _,
                biWidth: s.w,
                biHeight: s.h,
                biPlanes: 1,
                biBitCount: 24,
                biCompression: BI_RGB,
                biSizeImage: size as _,
                ..Default::default()
            };
            unsafe {
                bytes
                    .as_mut_ptr()
                    .cast::<BITMAPINFOHEADER>()
                    .write_unaligned(header);
            }
        }
        for (dest, src) in bytes[n..]
            .chunks_exact_mut(stride)
            .zip(s.data.chunks_exact(row).rev())
        {
            let pixels = src.as_chunks::<4>().0;
            if v5 {
                for (out, p) in dest.as_chunks_mut::<4>().0.iter_mut().zip(pixels) {
                    *out = [p[0], p[1], p[2], 255];
                }
            } else {
                for (out, p) in dest.as_chunks_mut::<3>().0.iter_mut().zip(pixels) {
                    out.copy_from_slice(&p[..3]);
                }
            }
        }
    })
}

struct Open;
impl Drop for Open {
    fn drop(&mut self) {
        unsafe {
            CloseClipboard();
        }
    }
}
impl Open {
    fn acquire(owner: HWND) -> Result<Self, String> {
        for attempt in 0..=12 {
            if attempt > 0 {
                std::thread::sleep(std::time::Duration::from_millis(5 << (attempt - 1).min(4)));
            }
            if unsafe { OpenClipboard(owner) } != 0 {
                return Ok(Self);
            }
        }
        Err(tr!(ClipboardBusy).into())
    }
}

pub fn copy(
    owner: HWND,
    shot: &Shot,
    png: Option<&[u8]>,
    ticket: u64,
    history_enabled: bool,
) -> Result<bool, String> {
    let classic = dib(shot, false)?;
    let modern = (shot.data.len() <= EXTRA_FORMAT_LIMIT)
        .then(|| dib(shot, true).ok())
        .flatten();
    let portable =
        png.and_then(|bytes| Block::new(bytes.len(), |dest| dest.copy_from_slice(bytes)).ok());
    let exclude = !history_enabled || shot.redacted;
    let privacy = |name| -> Result<_, String> {
        let format = unsafe { RegisterClipboardFormatW(name) };
        if owner.is_null() || format == 0 {
            return Err(tr!(ClipboardBusy).into());
        }
        Ok((format, Block::new(size_of::<u32>(), |_| {})?))
    };
    let history = exclude.then(|| privacy(PRIVATE[0])).transpose()?;
    let (cloud, no_cloud) = privacy(PRIVATE[1])?;
    let _guard = Open::acquire(owner)?;
    if ticket != LATEST.load(Ordering::Relaxed) {
        return Ok(false);
    }
    if unsafe { EmptyClipboard() } == 0 {
        return Err(tr!(ClipboardBusy).into());
    }
    if let Some((format, block)) = history {
        block.publish(format)?;
    }
    no_cloud.publish(cloud)?;
    classic.publish(CF_DIB.into())?;
    if let Some(block) = modern {
        let _ = block.publish(CF_DIBV5.into());
    }
    if let Some(block) = portable {
        let format = unsafe { RegisterClipboardFormatW(windows_sys::w!("PNG")) };
        if format != 0 {
            let _ = block.publish(format);
        }
    }
    if unsafe { GetClipboardData(CF_DIB.into()) }.is_null() {
        return Err(tr!(ClipboardBusy).into());
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Ole::CF_BITMAP;

    unsafe fn read(handle: HGLOBAL, size: usize) -> Vec<u8> {
        assert!(!handle.is_null());
        assert!(GlobalSize(handle) >= size);
        let ptr = GlobalLock(handle);
        assert!(!ptr.is_null());
        let data = std::slice::from_raw_parts(ptr.cast(), size).to_vec();
        GlobalUnlock(handle);
        data
    }

    #[test]
    fn opaque_dib_and_png() {
        let shot = Shot {
            redacted: false,
            w: 3,
            h: 2,
            data: vec![
                1, 2, 3, 0, 4, 5, 6, 0, 7, 8, 9, 9, 10, 11, 12, 30, 13, 14, 15, 0, 16, 17, 18, 255,
            ],
        };
        let classic = dib(&shot, false).unwrap();
        let modern = dib(&shot, true).unwrap();
        let a = unsafe { read(classic.0, 40 + 24) };
        let b = unsafe { read(modern.0, 124 + 24) };
        assert_eq!(
            a[..24],
            [
                40, 0, 0, 0, 3, 0, 0, 0, 2, 0, 0, 0, 1, 0, 24, 0, 0, 0, 0, 0, 24, 0, 0, 0
            ]
        );
        assert_eq!(
            a[40..],
            [
                10, 11, 12, 13, 14, 15, 16, 17, 18, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 0, 0
            ]
        );
        assert_eq!(
            b[..24],
            [
                124, 0, 0, 0, 3, 0, 0, 0, 2, 0, 0, 0, 1, 0, 32, 0, 3, 0, 0, 0, 24, 0, 0, 0
            ]
        );
        assert_eq!(
            b[40..56],
            [0, 0, 255, 0, 0, 255, 0, 0, 255, 0, 0, 0, 0, 0, 0, 255]
        );
        assert_eq!(
            b[124..],
            [
                10, 11, 12, 255, 13, 14, 15, 255, 16, 17, 18, 255, 1, 2, 3, 255, 4, 5, 6, 255, 7,
                8, 9, 255
            ]
        );
        let bytes = png(&shot).unwrap();
        let mut decoder = png::Decoder::new(std::io::Cursor::new(&bytes))
            .read_info()
            .unwrap();
        let mut pixels = [0; 18];
        decoder.next_frame(&mut pixels).unwrap();
        assert_eq!(
            pixels,
            [
                3, 2, 1, 6, 5, 4, 9, 8, 7, 12, 11, 10, 15, 14, 13, 18, 17, 16
            ]
        );
        if std::env::var("GLIMVO_CLIPBOARD_TEST").as_deref() == Ok("github-hosted") {
            unsafe { round_trip(shot, a, b, bytes) }
        }
    }

    unsafe fn round_trip(shot: Shot, classic: Vec<u8>, modern: Vec<u8>, bytes: Vec<u8>) {
        let owner = CreateWindowExW(
            0,
            windows_sys::w!("STATIC"),
            null_mut(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null_mut()),
            null_mut(),
        );
        assert!(!owner.is_null());
        let locked = Open::acquire(owner).unwrap();
        let hwnd = owner as usize;
        let mut private = shot.duplicate().unwrap();
        let worker = std::thread::spawn(move || {
            copy(hwnd as _, &shot, png(&shot).as_deref(), reserve(), true).unwrap()
        });
        std::thread::sleep(std::time::Duration::from_millis(180));
        drop(locked);
        assert!(worker.join().unwrap());
        {
            let _guard = Open::acquire(owner).unwrap();
            assert_eq!(GetClipboardOwner(), owner);
            let bitmap = GetClipboardData(CF_BITMAP.into());
            assert!(!bitmap.is_null());
            let mut info = BITMAP::default();
            assert_ne!(
                GetObjectW(bitmap, size_of::<BITMAP>() as _, (&raw mut info).cast()),
                0
            );
            assert_eq!((info.bmWidth, info.bmHeight), (3, 2));
            let format = RegisterClipboardFormatW(windows_sys::w!("PNG"));
            for (id, expected) in [
                (CF_DIB.into(), classic),
                (CF_DIBV5.into(), modern),
                (format, bytes),
            ] {
                assert_eq!(read(GetClipboardData(id), expected.len()), expected);
            }
            assert_eq!(
                IsClipboardFormatAvailable(RegisterClipboardFormatW(PRIVATE[0])),
                0
            );
            assert_eq!(
                read(GetClipboardData(RegisterClipboardFormatW(PRIVATE[1])), 4),
                [0; 4]
            );
        }
        for redacted in [false, true] {
            private.redacted = redacted;
            assert!(copy(owner, &private, None, reserve(), redacted).unwrap());
            let _guard = Open::acquire(owner).unwrap();
            for flag in PRIVATE {
                assert_eq!(
                    read(GetClipboardData(RegisterClipboardFormatW(flag)), 4),
                    [0; 4]
                );
            }
        }
        DestroyWindow(owner);
        println!(
            "Win32 clipboard readback passed after 180 ms contention: bitmap, DIB, DIBV5, PNG and privacy flags"
        );
    }
}
