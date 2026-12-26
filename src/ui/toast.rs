use super::*;

pub struct Preview {
    pub shot: Arc<Shot>,
    pub kind: &'static str,
    pub generation: u64,
    pub directory: std::path::PathBuf,
}
pub struct Toast {
    pub hwnd: HWND,
    pub preview: Preview,
    font: HFONT,
    hover: bool,
    timer: usize,
    selected: Option<usize>,
    w: i32,
    h: i32,
    bar: i32,
}
impl Drop for Toast {
    fn drop(&mut self) {
        unsafe {
            KillTimer(self.hwnd, self.timer);
            DestroyWindow(self.hwnd);
            DeleteObject(self.font);
        }
    }
}
impl Toast {
    pub unsafe fn new(preview: Preview) -> Result<Self, String> {
        if !preview.shot.valid() {
            return Err(tr!(Canvas).into());
        }
        let mut pos = POINT::default();
        GetCursorPos(&mut pos);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        if GetMonitorInfoW(MonitorFromPoint(pos, MONITOR_DEFAULTTONEAREST), &mut info) == 0 {
            return Err(last());
        }
        let work = info.rcWork;
        let hwnd = window(
            tr!(IdleTip),
            WS_POPUP | WS_CLIPCHILDREN,
            WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            Area {
                x: work.left,
                y: work.top,
                w: 1,
                h: 1,
            },
        )?;
        let dpi = GetDpiForWindow(hwnd) as i32;
        let w = 292 * dpi / 96;
        let h = 144 * dpi / 96;
        MoveWindow(hwnd, work.right - w - 16, work.bottom - h - 16, w, h, 0);
        theme::round_window(hwnd, 10);
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r);
        let t = Self {
            hwnd,
            preview,
            font: ui::Panel::font(dpi),
            w: r.right,
            h: r.bottom,
            bar: 36 * dpi / 96,
            hover: false,
            timer: 1,
            selected: None,
        };
        if t.font.is_null() {
            return Err(tr!(Font).into());
        }
        if !cfg!(test) {
            if SetTimer(hwnd, 1, 4200, None) == 0 {
                return Err(last());
            }
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        Ok(t)
    }
    fn index(&self, i: usize) -> usize {
        if i18n::rtl() { 3 - i } else { i }
    }
    pub fn action(&self, l: isize) -> Option<usize> {
        let x = l as i16 as i32;
        let y = (l >> 16) as i16 as i32;
        if x < 0 || x >= self.w || y < 0 || y >= self.h {
            return None;
        }
        if y < self.h - self.bar {
            return Some(1);
        }
        Some(self.index((x * 4 / self.w) as usize))
    }
    pub unsafe fn moved(&mut self, l: isize) {
        if !self.hover {
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as _,
                hwndTrack: self.hwnd,
                dwFlags: TME_LEAVE,
                dwHoverTime: 0,
            };
            if TrackMouseEvent(&mut track) != 0 {
                self.hover = true;
                KillTimer(self.hwnd, self.timer);
            }
        }
        let action = self.action(l);
        if action != self.selected {
            self.selected = action;
            self.paint()
        }
    }
    pub unsafe fn leave(&mut self) -> bool {
        self.hover = false;
        self.selected = None;
        self.paint();
        // A timer message posted before hover can still be in the event queue.
        KillTimer(self.hwnd, self.timer);
        self.timer = self.timer.wrapping_add(1).max(1);
        SetTimer(self.hwnd, self.timer, 3000, None) != 0
    }
    pub fn expires(&self, id: usize) -> bool {
        id == self.timer && !self.paused()
    }
    pub fn paused(&self) -> bool {
        self.hover
    }
    pub unsafe fn paint(&self) {
        let dc = GetDC(self.hwnd);
        if dc.is_null() {
            return;
        }
        theme::background(self.hwnd, dc);
        let s = &self.preview.shot;
        let top = self.h - self.bar;
        let ratio = ((self.w - 12) as f64 / s.w as f64)
            .min((top - 12) as f64 / s.h as f64)
            .min(1.);
        let w = ((s.w as f64 * ratio) as i32).max(1);
        let h = ((s.h as f64 * ratio) as i32).max(1);
        SetStretchBltMode(dc, HALFTONE);
        SetBrushOrgEx(dc, 0, 0, null_mut());
        StretchDIBits(
            dc,
            (self.w - w) / 2,
            (top - h) / 2,
            w,
            h,
            0,
            0,
            s.w,
            s.h,
            s.data.as_ptr().cast(),
            &screen::info(s.w, s.h),
            DIB_RGB_COLORS,
            SRCCOPY,
        );
        let old = SelectObject(dc, self.font);
        SelectObject(dc, GetStockObject(DC_BRUSH));
        SelectObject(dc, GetStockObject(DC_PEN));
        SetDCBrushColor(dc, theme::rgb(0x26262C));
        FillRect(
            dc,
            &RECT {
                left: 0,
                top,
                right: self.w,
                bottom: top + 1,
            },
            GetStockObject(DC_BRUSH),
        );
        SetBkMode(dc, TRANSPARENT as _);
        let pad_x = (self.w / 72).max(3);
        let pad_y = (self.bar / 7).max(4);
        let radius = (self.bar / 3).max(8);
        for (i, label) in [tr!(Copy), tr!(Edit), tr!(Pin), tr!(OpenDir)]
            .iter()
            .enumerate()
        {
            let x = self.index(i) as i32;
            let active = self.selected == Some(i);
            let mut r = RECT {
                left: x * self.w / 4 + pad_x,
                top: top + pad_y,
                right: (x + 1) * self.w / 4 - pad_x,
                bottom: self.h - pad_y + 1,
            };
            let bg = if active {
                theme::ACCENT
            } else {
                theme::SURFACE
            };
            SetDCBrushColor(dc, bg);
            SetDCPenColor(dc, bg);
            RoundRect(dc, r.left, r.top, r.right, r.bottom, radius, radius);
            SetTextColor(dc, if active { theme::BASE } else { theme::INK });
            DrawTextW(
                dc,
                wide(label).as_ptr(),
                -1,
                &mut r,
                DT_SINGLELINE
                    | DT_CENTER
                    | DT_VCENTER
                    | DT_NOPREFIX
                    | if i18n::rtl() { DT_RTLREADING } else { 0 },
            );
        }
        SelectObject(dc, old);
        ReleaseDC(self.hwnd, dc);
    }
}
