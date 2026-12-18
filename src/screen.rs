use super::*;
use windows_sys::Win32::{
    Graphics::Dwm::*,
    System::{DataExchange::*, Memory::*},
};
pub fn desktop() -> Area {
    unsafe {
        Area {
            x: GetSystemMetrics(SM_XVIRTUALSCREEN),
            y: GetSystemMetrics(SM_YVIRTUALSCREEN),
            w: GetSystemMetrics(SM_CXVIRTUALSCREEN),
            h: GetSystemMetrics(SM_CYVIRTUALSCREEN),
        }
    }
}
#[derive(Clone, Copy, Default)]
pub struct WindowRef {
    handle: usize,
    pid: u32,
}
impl WindowRef {
    pub fn bounds(self, desk: Area) -> Option<Area> {
        unsafe {
            let h = self.handle as HWND;
            let mut pid = 0;
            if GetWindowThreadProcessId(h, &mut pid) == 0
                || pid != self.pid
                || IsWindowVisible(h) == 0
                || IsIconic(h) != 0
            {
                return None;
            }
            let mut cloaked = 0u32;
            DwmGetWindowAttribute(h, DWMWA_CLOAKED as _, (&raw mut cloaked).cast(), 4);
            if cloaked != 0 {
                return None;
            }
            let mut r = RECT::default();
            if DwmGetWindowAttribute(
                h,
                DWMWA_EXTENDED_FRAME_BOUNDS as _,
                (&raw mut r).cast(),
                size_of::<RECT>() as _,
            ) < 0
                && GetWindowRect(h, &mut r) == 0
            {
                return None;
            }
            desk.clip(Area::between((r.left, r.top), (r.right, r.bottom)))
        }
    }
}
pub struct Target {
    pub area: Area,
    pub title: String,
    pub window: WindowRef,
}
pub fn targets(desk: Area) -> Vec<Target> {
    struct List {
        desk: Area,
        items: Vec<Target>,
    }
    unsafe extern "system" fn collect(h: HWND, l: isize) -> i32 {
        let list = &mut *(l as *mut List);
        if list.items.len() >= 512 {
            return 0;
        }
        if h == GetShellWindow() || GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT != 0 {
            return 1;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        let window = WindowRef {
            handle: h as usize,
            pid,
        };
        if let Some(mut area) = window.bounds(list.desk) {
            area.x -= list.desk.x;
            area.y -= list.desk.y;
            let mut name = [0u16; 128];
            let n = GetWindowTextW(h, name.as_mut_ptr(), 128);
            list.items.push(Target {
                area,
                title: String::from_utf16_lossy(&name[..n as usize]),
                window,
            });
        }
        1
    }
    let mut list = List {
        desk,
        items: vec![],
    };
    unsafe {
        EnumWindows(Some(collect), (&raw mut list) as isize);
    }
    list.items
}
pub fn hit(items: &[Target], p: Pt) -> Option<usize> {
    items.iter().position(|t| {
        let r = t.area;
        (r.x..r.x + r.w).contains(&p.0) && (r.y..r.y + r.h).contains(&p.1)
    })
}
pub fn info(w: i32, h: i32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as _,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    }
}
fn viewport(source: Area, w: i32, h: i32) -> Area {
    let scale = |n: i32, span: i32, original: i32| {
        ((i64::from(n) * i64::from(span) + i64::from(original) / 2) / i64::from(original))
            .clamp(1, i64::from(i32::MAX)) as i32
    };
    let height = scale(source.h, w, source.w);
    let (width, height) = if height <= h {
        (w, height)
    } else {
        (scale(source.w, h, source.h).min(w), h)
    };
    Area {
        x: (w - width) / 2,
        y: (h - height) / 2,
        w: width,
        h: height,
    }
}

pub struct Surface {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u8,
    w: i32,
    h: i32,
}
impl Surface {
    pub fn new(w: i32, h: i32) -> Result<Self, String> {
        unsafe {
            if pixel_bytes(w, h).is_none() {
                return Err(tr!(TooLarge).into());
            }
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return Err(last());
            }
            let mut bits = null_mut();
            let bmp = CreateDIBSection(dc, &info(w, h), DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            if bmp.is_null() || bits.is_null() {
                if !bmp.is_null() {
                    DeleteObject(bmp);
                }
                let e = last();
                DeleteDC(dc);
                return Err(e);
            }
            let old = SelectObject(dc, bmp);
            if old.is_null() {
                DeleteObject(bmp);
                DeleteDC(dc);
                return Err(tr!(Bitmap).into());
            }
            Ok(Self {
                dc,
                bmp,
                old,
                bits: bits.cast(),
                w,
                h,
            })
        }
    }
    pub fn grab(&mut self, r: Area) -> Result<(), String> {
        if r.w <= 0 || r.h <= 0 {
            return Err(tr!(OutsideSelection).into());
        }
        unsafe {
            let screen = GetDC(null_mut());
            if screen.is_null() {
                return Err(last());
            }
            let ok = if self.w == r.w && self.h == r.h {
                BitBlt(
                    self.dc,
                    0,
                    0,
                    r.w,
                    r.h,
                    screen,
                    r.x,
                    r.y,
                    SRCCOPY | CAPTUREBLT,
                )
            } else {
                let dst = viewport(r, self.w, self.h);
                SetStretchBltMode(self.dc, COLORONCOLOR);
                if (dst.w != self.w || dst.h != self.h)
                    && PatBlt(self.dc, 0, 0, self.w, self.h, BLACKNESS) == 0
                {
                    0
                } else {
                    StretchBlt(
                        self.dc, dst.x, dst.y, dst.w, dst.h, screen, r.x, r.y, r.w, r.h, SRCCOPY,
                    )
                }
            };
            ReleaseDC(null_mut(), screen);
            GdiFlush();
            if ok == 0 {
                Err(tr!(GrabFailed).into())
            } else {
                Ok(())
            }
        }
    }
    pub fn pointer(&mut self, r: Area) {
        unsafe {
            let mut cursor = CURSORINFO {
                cbSize: size_of::<CURSORINFO>() as _,
                ..Default::default()
            };
            if r.w <= 0
                || r.h <= 0
                || GetCursorInfo(&mut cursor) == 0
                || cursor.flags != CURSOR_SHOWING
                || !(r.x..r.x.saturating_add(r.w)).contains(&cursor.ptScreenPos.x)
                || !(r.y..r.y.saturating_add(r.h)).contains(&cursor.ptScreenPos.y)
            {
                return;
            }
            let mut icon = ICONINFO::default();
            if GetIconInfo(cursor.hCursor, &mut icon) == 0 {
                return;
            }
            let mut bitmap = BITMAP::default();
            let mono = icon.hbmColor.is_null();
            let src = if mono { icon.hbmMask } else { icon.hbmColor };
            if GetObjectW(src, size_of::<BITMAP>() as _, (&raw mut bitmap).cast()) != 0 {
                let dst = viewport(r, self.w, self.h);
                let sx = |x: i32| ((x as i64 * dst.w as i64) / r.w as i64) as i32;
                let sy = |y: i32| ((y as i64 * dst.h as i64) / r.h as i64) as i32;
                let x = dst.x + sx(cursor.ptScreenPos.x - r.x - icon.xHotspot as i32);
                let y = dst.y + sy(cursor.ptScreenPos.y - r.y - icon.yHotspot as i32);
                DrawIconEx(
                    self.dc,
                    x,
                    y,
                    cursor.hCursor,
                    sx(bitmap.bmWidth).clamp(1, dst.w),
                    sy(bitmap.bmHeight / if mono { 2 } else { 1 }).clamp(1, dst.h),
                    0,
                    null_mut(),
                    DI_NORMAL,
                );
                GdiFlush();
            }
            if !mono {
                DeleteObject(icon.hbmColor);
            }
            DeleteObject(icon.hbmMask);
        }
    }
    pub fn region(&self, r: Area) -> Result<Shot, String> {
        if r.clip(Area {
            x: 0,
            y: 0,
            w: self.w,
            h: self.h,
        }) != Some(r)
        {
            return Err(tr!(OutsideSelection).into());
        }
        let mut data = pixel_buffer(r.w, r.h)?;
        for y in r.y..r.y + r.h {
            let start = ((y * self.w + r.x) * 4) as usize;
            data.extend_from_slice(&self.bytes()[start..start + r.w as usize * 4]);
        }
        Ok(Shot {
            w: r.w,
            h: r.h,
            data,
        })
    }
    pub fn load(&mut self, s: &Shot) -> Result<(), String> {
        if s.w != self.w || s.h != self.h || s.data.len() != self.bytes().len() {
            return Err(tr!(Canvas).into());
        }
        unsafe {
            self.bits
                .copy_from_nonoverlapping(s.data.as_ptr(), s.data.len())
        }
        Ok(())
    }
    pub fn bytes(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.bits, (self.w * self.h * 4) as usize) }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}
pub fn grab(r: Area) -> Result<Shot, String> {
    let mut surface = Surface::new(r.w, r.h)?;
    surface.grab(r)?;
    surface.region(Area { x: 0, y: 0, ..r })
}
use std::sync::atomic::{AtomicU64, Ordering};
static LAST_COPY: AtomicU64 = AtomicU64::new(0);
pub fn reserve_copy() -> u64 {
    LAST_COPY.fetch_add(1, Ordering::Relaxed).wrapping_add(1)
}
unsafe fn private_formats() -> bool {
    for name in [
        windows_sys::w!("CanIncludeInClipboardHistory"),
        windows_sys::w!("CanUploadToCloudClipboard"),
    ] {
        let format = RegisterClipboardFormatW(name);
        if format == 0 {
            return false;
        }
        let data = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, size_of::<u32>());
        if data.is_null() {
            return false;
        }
        if SetClipboardData(format, data).is_null() {
            GlobalFree(data);
            return false;
        }
    }
    true
}
pub fn copy(owner: HWND, s: &Shot, id: u64) -> Result<(), String> {
    if !s.valid() {
        return Err(tr!(Canvas).into());
    }
    unsafe {
        let n = size_of::<BITMAPINFOHEADER>();
        let mem = GlobalAlloc(GMEM_MOVEABLE, n + s.data.len());
        if mem.is_null() {
            return Err(last());
        }
        let p = GlobalLock(mem).cast::<u8>();
        if p.is_null() {
            GlobalFree(mem);
            return Err(tr!(ClipboardMemory).into());
        }
        let mut header = info(s.w, s.h).bmiHeader;
        header.biHeight = s.h;
        p.cast::<BITMAPINFOHEADER>().write(header);
        let stride = s.w as usize * 4;
        for (i, row) in s.data.chunks_exact(stride).rev().enumerate() {
            p.add(n + i * stride)
                .copy_from_nonoverlapping(row.as_ptr(), stride);
        }
        GlobalUnlock(mem);
        for _ in 0..8 {
            if OpenClipboard(owner) != 0 {
                if id != LAST_COPY.load(Ordering::Relaxed) {
                    CloseClipboard();
                    GlobalFree(mem);
                    return Ok(());
                }
                let ok = EmptyClipboard() != 0
                    && private_formats()
                    && !SetClipboardData(8, mem).is_null();
                CloseClipboard();
                if ok {
                    return Ok(());
                }
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(8))
        }
        GlobalFree(mem);
        Err(tr!(ClipboardBusy).into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recording_keeps_aspect_ratio() {
        let source = Area::between((-40, -10), (120, 80));
        assert_eq!(
            viewport(source, 320, 180),
            Area::between((0, 0), (320, 180))
        );
        assert_eq!(
            viewport(source, 320, 240),
            Area::between((0, 30), (320, 210))
        );
        assert_eq!(
            viewport(source, 400, 180),
            Area::between((40, 0), (360, 180))
        );
        assert_eq!(viewport(Area::between((0, 0), (1, 32767)), 640, 360).w, 1);
        assert_eq!(viewport(Area::between((0, 0), (32767, 1)), 640, 360).h, 1);
    }
}
