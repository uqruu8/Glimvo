use super::*;
pub struct Pin {
    pub hwnd: HWND,
    shot: Arc<Shot>,
    w: i32,
    h: i32,
}
impl Drop for Pin {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}
impl Pin {
    pub unsafe fn show(s: &Arc<Shot>) -> Result<Self, String> {
        if !s.valid() {
            return Err(tr!(Canvas).into());
        }
        let mut work = RECT::default();
        if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0) == 0 {
            return Err(last());
        }
        let scale = (0.6 * (work.right - work.left) as f64 / s.w as f64)
            .min(0.6 * (work.bottom - work.top) as f64 / s.h as f64)
            .min(1.);
        let w = ((s.w as f64 * scale) as i32).max(1);
        let h = ((s.h as f64 * scale) as i32).max(1);
        let r = Area {
            x: work.right - w - 28,
            y: work.top + 28,
            w,
            h,
        };
        let hwnd = window(
            tr!(PinTitle),
            WS_POPUP | WS_CLIPCHILDREN,
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            r,
        )?;
        theme::round_window(hwnd, 10);
        if !cfg!(test) {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        Ok(Self {
            hwnd,
            shot: Arc::clone(s),
            w,
            h,
        })
    }
    pub unsafe fn paint(&self) {
        let dc = GetDC(self.hwnd);
        if dc.is_null() {
            return;
        }
        let s = &self.shot;
        SetStretchBltMode(dc, HALFTONE);
        SetBrushOrgEx(dc, 0, 0, null_mut());
        StretchDIBits(
            dc,
            0,
            0,
            self.w,
            self.h,
            0,
            0,
            s.w,
            s.h,
            s.data.as_ptr().cast(),
            &screen::info(s.w, s.h),
            DIB_RGB_COLORS,
            SRCCOPY,
        );
        ReleaseDC(self.hwnd, dc);
    }
}
