use super::*;

unsafe extern "system" fn present(
    hwnd: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    data: usize,
) -> isize {
    let blit = |dc, r: RECT| {
        BitBlt(
            dc,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            data as HDC,
            r.left,
            r.top,
            SRCCOPY,
        );
    };
    match msg {
        WM_GETMINMAXINFO if l != 0 => {
            let dpi = ui::monitor(hwnd).map_or(96, |(_, dpi)| dpi);
            let limits = &mut *(l as *mut MINMAXINFO);
            limits.ptMinTrackSize = POINT {
                x: 524 * dpi / 96,
                y: 370 * dpi / 96,
            };
            0
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            if !dc.is_null() {
                blit(dc, ps.rcPaint);
                EndPaint(hwnd, &ps);
            }
            0
        }
        WM_PRINTCLIENT => {
            let mut r = RECT::default();
            GetClientRect(hwnd, &mut r);
            blit(w as HDC, r);
            0
        }
        _ => DefSubclassProc(hwnd, msg, w, l),
    }
}

pub struct Buffer {
    hwnd: HWND,
    frame: screen::Surface,
}
impl Buffer {
    pub unsafe fn new(hwnd: HWND) -> Result<Self, String> {
        let mut r = RECT::default();
        GetClientRect(hwnd, &mut r);
        let frame = screen::Surface::new(r.right.max(1), r.bottom.max(1))?;
        if SetWindowSubclass(hwnd, Some(present), 1, frame.dc as usize) == 0 {
            return Err(last());
        }
        Ok(Self { hwnd, frame })
    }
    pub unsafe fn begin(&mut self, rect: RECT) -> Result<HDC, String> {
        if self.frame.size() != (rect.right, rect.bottom) {
            let frame = screen::Surface::new(rect.right, rect.bottom)?;
            if SetWindowSubclass(self.hwnd, Some(present), 1, frame.dc as usize) == 0 {
                return Err(last());
            }
            self.frame = frame;
        }
        Ok(self.frame.dc)
    }
}
impl Drop for Buffer {
    fn drop(&mut self) {
        unsafe {
            RemoveWindowSubclass(self.hwnd, Some(present), 1);
        }
    }
}
