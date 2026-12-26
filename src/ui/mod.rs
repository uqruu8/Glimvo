pub(super) mod icon;
pub(super) mod pin;
pub(super) mod theme;
pub(super) mod toast;

use super::*;
pub const APPLY: usize = 101;
pub const CANCEL: usize = 102;
pub const CLOSE: usize = 103;
pub const MINIMIZE: usize = 104;
pub const MAXIMIZE: usize = 105;
pub const FIRST: usize = 50;
pub const RESET: usize = 55;
pub const BROWSE: usize = 32;
pub const OPEN: usize = 33;
pub const CHIPS: [&str; 3] = ["{date}", "{time}", "{kind}"];
pub const SETTINGS_W: i32 = 792;
pub const SETTINGS_H: i32 = 504;
pub const MIN_SETTINGS_H: i32 = 396;

fn fit(dpi: i32, work: RECT, editor: bool) -> i32 {
    let (width, height) = if editor {
        (750, 300)
    } else {
        (SETTINGS_W, MIN_SETTINGS_H)
    };
    dpi.min((work.right - work.left - 24) * 96 / width)
        .min((work.bottom - work.top - 58) * 96 / height)
        .max(64)
}

pub unsafe fn monitor(hwnd: HWND) -> Option<(RECT, i32)> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as _,
        ..Default::default()
    };
    if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) == 0 {
        return None;
    }
    let editor = GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_MAXIMIZEBOX != 0;
    Some((
        info.rcWork,
        fit(GetDpiForWindow(hwnd) as i32, info.rcWork, editor),
    ))
}

pub fn scaled([x, y, w, h]: [i32; 4], dpi: i32) -> [i32; 4] {
    let px = |n: i32| n * dpi / 96;
    [px(x), px(y), px(x + w) - px(x), px(y + h) - px(y)]
}

static LOOK: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn look() -> Appearance {
    let packed = LOOK.load(std::sync::atomic::Ordering::Relaxed);
    Appearance {
        scheme: Appearance::SCHEMES[(packed as usize & 15).min(Appearance::SCHEMES.len() - 1)],
        accent: Appearance::ACCENTS[((packed >> 4) as usize).min(Appearance::ACCENTS.len() - 1)],
    }
}

pub fn set_look(a: Appearance) {
    let packed = (a.scheme as u8) | ((a.accent as u8) << 4);
    LOOK.store(packed, std::sync::atomic::Ordering::Relaxed);
}

pub struct Panel {
    pub hwnd: HWND,
    font: HFONT,
    pub scale: i32,
    layout_width: i32,
    pub host: std::cell::Cell<HWND>,
    controls: std::cell::RefCell<Vec<(HWND, usize, [i32; 4])>>,
}
impl Drop for Panel {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
            DeleteObject(self.font);
        }
    }
}
impl Panel {
    pub unsafe fn new(title: &str, w: i32, h: i32, editor: bool) -> Result<Self, String> {
        let mut work = RECT::default();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0);
        let dpi = fit(GetDpiForSystem() as i32, work, editor);
        let style = if editor {
            WS_POPUP | WS_CLIPCHILDREN | WS_MINIMIZEBOX | WS_MAXIMIZEBOX
        } else {
            WS_POPUP | WS_CLIPCHILDREN
        };
        let bounds = RECT {
            right: w * dpi / 96,
            bottom: h * dpi / 96,
            ..Default::default()
        };
        let width = (bounds.right - bounds.left).min(work.right - work.left);
        let height = (bounds.bottom - bounds.top).min(work.bottom - work.top);
        let hwnd = window(
            title,
            style | WS_CLIPCHILDREN,
            0,
            Area {
                x: work.left + (work.right - work.left - width) / 2,
                y: work.top + (work.bottom - work.top - height) / 2,
                w: width,
                h: height,
            },
        )?;
        let font = Self::font(dpi);
        if font.is_null() {
            DestroyWindow(hwnd);
            return Err(tr!(Font).into());
        }
        theme::titlebar(hwnd);
        Ok(Self {
            hwnd,
            font,
            scale: dpi,
            layout_width: if editor { 744 } else { w },
            host: std::cell::Cell::new(hwnd),
            controls: Default::default(),
        })
    }
    pub unsafe fn font(dpi: i32) -> HFONT {
        CreateFontW(
            -15 * dpi / 96,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET.into(),
            0,
            0,
            CLEARTYPE_QUALITY.into(),
            0,
            windows_sys::w!("Segoe UI"),
        )
    }
    pub unsafe fn rescale(&mut self, dpi: i32) -> Result<(), String> {
        if dpi == self.scale || !(64..=768).contains(&dpi) {
            return Ok(());
        }
        let font = Self::font(dpi);
        if font.is_null() {
            return Err(tr!(ResizeFont).into());
        }
        for &(h, _, rect) in self.controls.get_mut().iter() {
            let [x, y, w, height] = scaled(rect, dpi);
            SendMessageW(h, WM_SETFONT, font as usize, 0);
            MoveWindow(h, x, y, w, height, 1);
        }
        DeleteObject(self.font);
        self.font = font;
        self.scale = dpi;
        InvalidateRect(self.hwnd, null_mut(), 1);
        Ok(())
    }
    pub unsafe fn monitor_changed(&mut self) -> Result<(), String> {
        let Some((work, dpi)) = monitor(self.hwnd) else {
            return Ok(());
        };
        let mut r = RECT::default();
        if self.scale == dpi || GetWindowRect(self.hwnd, &mut r) == 0 {
            return Ok(());
        }
        let (w, h) = (work.right - work.left, work.bottom - work.top);
        let editor = GetWindowLongW(self.hwnd, GWL_STYLE) as u32 & WS_MAXIMIZEBOX != 0;
        let mut client = RECT::default();
        GetClientRect(self.hwnd, &mut client);
        let bounds = RECT {
            right: if editor {
                (client.right * 96 / self.scale).max(750)
            } else {
                SETTINGS_W
            } * dpi
                / 96,
            bottom: if editor {
                (client.bottom * 96 / self.scale).max(300)
            } else {
                ((client.bottom * 96 + self.scale / 2) / self.scale)
                    .clamp(MIN_SETTINGS_H, SETTINGS_H)
            } * dpi
                / 96,
            ..Default::default()
        };
        let width = (bounds.right - bounds.left).min(w);
        let height = (bounds.bottom - bounds.top).min(h);
        self.rescale(dpi)?;
        if IsZoomed(self.hwnd) == 0 && IsIconic(self.hwnd) == 0 {
            MoveWindow(
                self.hwnd,
                r.left.clamp(work.left, work.right - width),
                r.top.clamp(work.top, work.bottom - height),
                width,
                height,
                1,
            );
        }
        Ok(())
    }
    pub unsafe fn show(&self) {
        if cfg!(test) {
            return;
        }
        ShowWindow(self.hwnd, SW_SHOW);
        SetForegroundWindow(self.hwnd);
    }
    pub unsafe fn control(
        &self,
        class: &str,
        label: &str,
        id: usize,
        flags: u32,
        rect: [i32; 4],
    ) -> Result<HWND, String> {
        let mut rect = rect;
        let mut flags = if class == "BUTTON" && flags == 0 {
            BS_OWNERDRAW as _
        } else {
            flags
        };
        let rtl = i18n::rtl();
        if rtl {
            rect[0] = self.layout_width - rect[0] - rect[2];
            if class == "STATIC" {
                flags |= 2;
            }

            if class == "EDIT" && id == 207 {
                flags |= ES_RIGHT as u32
            }
        }
        let [x, y, w, h] = scaled(rect, self.scale);
        let mut ex = 0;
        if rtl
            && (!matches!(class, "EDIT" | "COMBOBOX") || id == 207)
            && !matches!(id,40..=43|50..=54|80..=83)
        {
            ex |= WS_EX_RTLREADING
        }
        let style = WS_VISIBLE | WS_CHILD | flags | if class == "STATIC" { 0 } else { WS_TABSTOP };
        let child = CreateWindowExW(
            ex,
            wide(class).as_ptr(),
            wide(label).as_ptr(),
            style,
            x,
            y,
            w,
            h,
            self.host.get(),
            id as _,
            GetModuleHandleW(null_mut()),
            null_mut(),
        );
        if child.is_null() {
            return Err(last());
        }
        self.controls.borrow_mut().push((child, id, rect));
        if class == "BUTTON" {
            theme::watch(child);
        } else if class == "EDIT" {
            let limit = match id {
                11 => 8192,
                12 => 1024,
                _ => 512,
            };
            SendMessageW(
                child,
                windows_sys::Win32::UI::Controls::EM_SETLIMITTEXT,
                limit,
                0,
            );
        }
        SendMessageW(child, WM_SETFONT, self.font as usize, 1);
        Ok(child)
    }
    pub unsafe fn button(&self, label: &str, id: usize, r: [i32; 4]) -> Result<(), String> {
        self.control("BUTTON", label, id, 0, r)?;
        Ok(())
    }
    pub fn item(&self, id: usize) -> HWND {
        self.controls
            .borrow()
            .iter()
            .find(|(_, key, _)| *key == id)
            .map_or(null_mut(), |(hwnd, _, _)| *hwnd)
    }
    pub unsafe fn text(&self, id: i32) -> String {
        let h = self.item(id as usize);
        let mut data = vec![0u16; GetWindowTextLengthW(h).clamp(0, 8193) as usize + 1];
        let n = GetWindowTextW(h, data.as_mut_ptr(), data.len() as i32);
        String::from_utf16_lossy(&data[..n as usize])
    }
    pub unsafe fn set(&self, id: usize, text: &str) {
        let h = self.item(id);
        SetWindowTextW(h, wide(text).as_ptr());
        if id == 56 && !h.is_null() {
            let mut r = RECT::default();
            GetClientRect(h, &mut r);
            MapWindowPoints(h, self.hwnd, (&raw mut r).cast(), 2);
            InvalidateRect(self.hwnd, &r, 0);
        }
    }
    pub unsafe fn show_controls(&self, visible: impl Fn(usize) -> bool) -> i32 {
        let mut bottom = 0;
        for &(h, id, [_, y, _, height]) in self.controls.borrow().iter() {
            let show = visible(id);
            if show && GetParent(h) != self.hwnd {
                bottom = bottom.max(y + height);
            }
            if show != (GetWindowLongW(h, GWL_STYLE) as u32 & WS_VISIBLE != 0) {
                ShowWindow(h, if show { SW_SHOWNA } else { SW_HIDE });
            }
        }
        bottom
    }
    pub unsafe fn follow(&self, other: &Self) {
        let mut r = RECT::default();
        GetWindowRect(other.hwnd, &mut r);
        SetWindowPos(
            self.hwnd,
            null_mut(),
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
}
pub fn apply(new: &Config) -> Result<(), String> {
    if new.save {
        folder::ensure(&new.dir)?
    }
    persist(new)
}
pub fn persist(new: &Config) -> Result<(), String> {
    new.write(&settings_path()).map_err(|e| tr!(WriteFailed, e))
}
