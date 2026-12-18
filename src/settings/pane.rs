use super::*;

const ANIMATE: usize = 11;

#[derive(Clone, Copy, Default)]
struct Scroll {
    extent: i32,
    viewport: i32,
    offset: i32,
    target: i32,
    remainder: i32,
}
impl Scroll {
    fn limit(self) -> i32 {
        (self.extent - self.viewport).max(0)
    }
    fn jump(&mut self, position: i32) {
        self.offset = position.clamp(0, self.limit());
        self.target = self.offset;
    }
    fn wheel(&mut self, delta: i32, line: i32) {
        let amount = self.remainder - delta * line;
        self.remainder = amount % 120;
        self.target = (self.target + amount / 120).clamp(0, self.limit());
    }
    fn step(&mut self) {
        let distance = self.target - self.offset;
        self.offset += distance.signum() * ((distance.abs() + 2) / 3);
    }
    fn thumb(self, minimum: i32) -> (i32, i32) {
        let length = (self.viewport * self.viewport / self.extent.max(1))
            .clamp(minimum.min(self.viewport), self.viewport);
        let y = self.offset * (self.viewport - length) / self.limit().max(1);
        (y, length)
    }
}

pub(super) struct Pane {
    owner: HWND,
    clip: HWND,
    pub body: HWND,
    pub height: Cell<i32>,
    dpi: Cell<i32>,
    origin: Cell<POINT>,
    scroll: Cell<Scroll>,
    drag: Cell<Option<i32>>,
    active: Cell<bool>,
    rtl: bool,
}
impl Pane {
    pub unsafe fn new(owner: HWND, dpi: i32) -> Result<Self, String> {
        let child = |parent, id: usize| {
            let hwnd = CreateWindowExW(
                WS_EX_CONTROLPARENT,
                CLASS,
                null_mut(),
                WS_CHILD | WS_VISIBLE | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                0,
                0,
                0,
                0,
                parent,
                id as _,
                GetModuleHandleW(null_mut()),
                null_mut(),
            );
            if hwnd.is_null() {
                Err(last())
            } else {
                Ok(hwnd)
            }
        };
        let clip = child(owner, 301)?;
        let body = child(clip, 302)?;
        Ok(Self {
            owner,
            clip,
            body,
            dpi: Cell::new(dpi),
            height: Cell::new(CARD_H),
            origin: Cell::default(),
            scroll: Cell::default(),
            drag: Cell::default(),
            active: Cell::default(),
            rtl: i18n::rtl(),
        })
    }
    fn px(&self, n: i32) -> i32 {
        n * self.dpi.get() / 96
    }
    pub unsafe fn stop(&self) {
        if self.active.replace(false) {
            KillTimer(self.owner, ANIMATE);
        }
    }
    pub unsafe fn resize(&self, dpi: i32) {
        self.layout(dpi, self.height.get(), false);
    }
    pub unsafe fn layout(&self, dpi: i32, height: i32, reset: bool) {
        self.stop();
        if self.drag.take().is_some() && GetCapture() == self.owner {
            ReleaseCapture();
        }
        self.dpi.set(dpi);
        self.height.set(height);
        let mut client = RECT::default();
        GetClientRect(self.owner, &mut client);
        let top = self.px(CARD_TOP);
        let full = self.px(CARD_TOP + height);
        let width = self.px(SETTINGS_W);
        let extent = full - top;
        let viewport =
            (client.bottom - top - self.px(SETTINGS_H - CARD_TOP - CARD_H)).clamp(1, extent);
        let mut scroll = Scroll {
            extent,
            viewport,
            ..Scroll::default()
        };
        if !reset {
            scroll.jump(self.scroll.get().offset);
        }
        self.scroll.set(scroll);
        let left = if self.rtl {
            width - self.px(END)
        } else {
            self.px(CONTENT)
        };
        self.origin.set(POINT { x: left, y: top });
        let flags = SWP_NOZORDER | SWP_NOACTIVATE;
        SetWindowPos(
            self.clip,
            null_mut(),
            left,
            top,
            self.px(END) - self.px(CONTENT),
            viewport,
            flags,
        );
        SetWindowPos(
            self.body,
            null_mut(),
            -left,
            -top - scroll.offset,
            width,
            full,
            flags,
        );
        let y = client.bottom - self.px(60);
        for (id, x, w) in [(CANCEL, END - 224, 104), (APPLY, END - 110, 110)] {
            let x = if self.rtl { SETTINGS_W - x - w } else { x };
            SetWindowPos(
                GetDlgItem(self.owner, id as _),
                null_mut(),
                self.px(x),
                y,
                0,
                0,
                flags | SWP_NOSIZE,
            );
        }
        InvalidateRect(self.owner, null_mut(), 0);
    }
    fn gutter(&self) -> RECT {
        let top = self.origin.get().y;
        let left = if self.rtl {
            self.px(4)
        } else {
            self.px(END + 4)
        };
        RECT {
            left,
            right: left + self.px(20),
            top,
            bottom: top + self.scroll.get().viewport,
        }
    }
    pub fn thumb(&self) -> Option<RECT> {
        let scroll = self.scroll.get();
        if scroll.limit() == 0 {
            return None;
        }
        let (y, length) = scroll.thumb(self.px(28));
        let mut rect = self.gutter();
        let inset = self.px(if self.drag.get().is_some() { 6 } else { 7 });
        rect.left += inset;
        rect.right -= inset;
        rect.top += y;
        rect.bottom = rect.top + length;
        Some(rect)
    }
    unsafe fn update(&self, mut scroll: Scroll) {
        if scroll.offset == scroll.target {
            self.stop();
        } else if !self.active.get() {
            if SetTimer(self.owner, ANIMATE, 15, None) == 0 {
                scroll.jump(scroll.target);
            } else {
                self.active.set(true);
            }
        }
        let last = self.scroll.replace(scroll);
        if scroll.offset != last.offset {
            let origin = self.origin.get();
            SetWindowPos(
                self.body,
                null_mut(),
                -origin.x,
                -origin.y - scroll.offset,
                0,
                0,
                SWP_NOZORDER | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            InvalidateRect(self.owner, &self.gutter(), 0);
        }
    }
    pub unsafe fn page(&self, down: bool) -> bool {
        let mut s = self.scroll.get();
        if s.limit() == 0 {
            return false;
        }
        let distance = (s.viewport - self.px(24)).max(1);
        s.target = (s.target + if down { distance } else { -distance }).clamp(0, s.limit());
        self.update(s);
        true
    }
    pub unsafe fn reveal(&self, child: HWND) {
        let mut s = self.scroll.get();
        if s.limit() == 0 || GetParent(child) != self.body {
            return;
        }
        let mut r = RECT::default();
        GetWindowRect(child, &mut r);
        MapWindowPoints(null_mut(), self.clip, (&raw mut r).cast(), 2);
        let pad = self.px(12);
        let delta = (r.top - pad).min(0) + (r.bottom + pad - s.viewport).max(0);
        if delta != 0 || self.active.get() {
            s.jump(s.offset + delta);
            self.update(s);
        }
    }
    pub unsafe fn event(&self, msg: u32, w: usize, l: isize) -> bool {
        let mut s = self.scroll.get();
        let x = l as i16 as i32;
        let y = (l >> 16) as i16 as i32;
        match msg {
            WM_TIMER if w == ANIMATE => {
                if self.active.get() {
                    s.step();
                    self.update(s);
                }
            }
            WM_MOUSEWHEEL if s.limit() > 0 => {
                s.wheel((w >> 16) as i16 as i32, self.px(54));
                self.update(s);
            }
            WM_LBUTTONDOWN if s.limit() > 0 && PtInRect(&self.gutter(), POINT { x, y }) != 0 => {
                let (pos, size) = s.thumb(self.px(28));
                let delta = y - self.origin.get().y - pos;
                if (0..size).contains(&delta) {
                    s.jump(s.offset);
                    self.update(s);
                    self.drag.set(Some(delta));
                    SetCapture(self.owner);
                    InvalidateRect(self.owner, &self.gutter(), 0);
                } else {
                    self.page(delta >= size);
                }
            }
            WM_MOUSEMOVE if self.drag.get().is_some() => {
                let (_, size) = s.thumb(self.px(28));
                let top = y - self.origin.get().y - self.drag.get().unwrap_or(0);
                s.jump(top * s.limit() / (s.viewport - size).max(1));
                self.update(s);
            }
            WM_LBUTTONUP | WM_CAPTURECHANGED if self.drag.take().is_some() => {
                if msg == WM_LBUTTONUP {
                    ReleaseCapture();
                }
                InvalidateRect(self.owner, &self.gutter(), 0);
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wheel_preserves_fractional_deltas_and_stops_exactly() {
        let mut s = Scroll {
            extent: 500,
            viewport: 210,
            ..Scroll::default()
        };
        for _ in 0..120 {
            s.wheel(-1, 54);
        }
        assert_eq!(s.target, 54);
        for _ in 0..18 {
            let previous = s.offset;
            s.step();
            assert!((previous..=s.target).contains(&s.offset));
        }
        assert_eq!(s.offset, s.target);
        s.wheel(-2400, 54);
        assert_eq!(s.target, 290);
        s.step();
        s.wheel(2400, 54);
        for _ in 0..18 {
            s.step();
        }
        assert_eq!((s.offset, s.target), (0, 0));
    }

    #[test]
    fn thumb_reaches_both_ends_and_respects_minimum_size() {
        let mut s = Scroll {
            extent: 9000,
            viewport: 200,
            ..Scroll::default()
        };
        assert_eq!(s.thumb(28), (0, 28));
        s.jump(i32::MAX);
        assert_eq!(s.thumb(28), (172, 28));
        s.extent = 100;
        s.jump(100);
        assert_eq!(s.limit(), 0);
        assert_eq!(s.thumb(28), (0, 200));
    }
}
