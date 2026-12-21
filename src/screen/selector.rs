use super::*;
pub struct View {
    pub hwnd: HWND,
    pub r: Area,
    pub shot: screen::Surface,
    pub start: Option<Pt>,
    pub dragged: bool,
    pub end: Pt,
    pub action: usize,
    pub previous: Option<Area>,
    pub windows: Vec<screen::Target>,
    pub hovered: Option<usize>,
    pub hud: RECT,
    badge: Option<screen::Surface>,
    pub font: HFONT,
}
impl Drop for View {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
            DeleteObject(self.font);
        }
    }
}
impl View {
    #[cfg(test)]
    pub(crate) unsafe fn for_test(hwnd: HWND, r: Area, shot: screen::Surface) -> Self {
        Self {
            hwnd,
            r,
            shot,
            start: None,
            dragged: false,
            end: (0, 0),
            action: 1,
            previous: None,
            windows: Vec::new(),
            hovered: None,
            hud: RECT::default(),
            badge: None,
            font: ui::Panel::font(96),
        }
    }

    pub unsafe fn select(action: usize, last: Option<Area>) -> Result<Self, String> {
        let r = screen::desktop();
        let windows = if matches!(action, 3..=5) {
            screen::targets(r)
        } else {
            vec![]
        };
        let mut shot = screen::Surface::new(r.w, r.h)?;
        shot.grab(r)?;
        let hwnd = window(
            tr!(SelectTitle),
            WS_POPUP,
            WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            r,
        )?;
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        let end = (
            (pt.x - r.x).clamp(0, r.w - 1),
            (pt.y - r.y).clamp(0, r.h - 1),
        );
        let hovered = screen::hit(&windows, end);
        let font = ui::Panel::font(GetDpiForWindow(hwnd) as i32);
        if font.is_null() {
            DestroyWindow(hwnd);
            return Err(tr!(Font).into());
        }
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        SetFocus(hwnd);
        Ok(Self {
            hwnd,
            r,
            shot,
            start: None,
            dragged: false,
            end,
            action,
            previous: last
                .filter(|_| matches!(action, 1 | 4 | 5 | 8))
                .and_then(|a| r.clip(a)),
            windows,
            hovered,
            font,
            hud: RECT::default(),
            badge: None,
        })
    }
    pub fn point(&self, l: isize) -> Pt {
        (
            (l as i16 as i32).clamp(0, self.r.w),
            ((l >> 16) as i16 as i32).clamp(0, self.r.h),
        )
    }
    pub unsafe fn paint(&mut self) {
        let dc = GetDC(self.hwnd);
        if dc.is_null() {
            return;
        }
        BitBlt(dc, 0, 0, self.r.w, self.r.h, self.shot.dc, 0, 0, SRCCOPY);
        self.outline(dc, None);
        ReleaseDC(self.hwnd, dc);
    }
    pub fn window_mode(&self, end: Pt) -> bool {
        self.action == 3
            || matches!(self.action, 4 | 5)
                && self.start.is_none_or(|p| !self.dragged && is_click(p, end))
    }
    fn bounds(&self) -> Option<Area> {
        if self.window_mode(self.end) {
            self.hovered.map(|i| self.windows[i].area)
        } else {
            self.start.map(|p| Area::between(p, self.end))
        }
    }
    fn frame_bounds(&self) -> Option<Area> {
        let mut r = self.bounds()?;
        r.w = r.w.max(1);
        r.h = r.h.max(1);
        r.x = r.x.min(self.r.w - r.w);
        r.y = r.y.min(self.r.h - r.h);
        Some(r)
    }
    pub unsafe fn drag(&mut self, end: Pt) {
        if end == self.end {
            return;
        }
        let previous = self.frame_bounds();
        if self.start.is_some_and(|p| !is_click(p, end)) {
            self.dragged = true;
        }
        self.end = end;
        self.hovered = screen::hit(&self.windows, end);
        let dc = GetDC(self.hwnd);
        if dc.is_null() {
            InvalidateRect(self.hwnd, std::ptr::null(), 0);
            return;
        }
        self.outline(dc, previous);
        ReleaseDC(self.hwnd, dc);
    }
    pub unsafe fn nudge(&self, vk: isize) {
        let step = if GetKeyState(VK_SHIFT as _) < 0 {
            10
        } else {
            1
        };
        let (dx, dy) = match vk {
            37 => (-step, 0),
            38 => (0, -step),
            39 => (step, 0),
            40 => (0, step),
            _ => return,
        };
        SetCursorPos(
            self.r.x + (self.end.0 + dx).clamp(0, self.r.w - 1),
            self.r.y + (self.end.1 + dy).clamp(0, self.r.h - 1),
        );
    }
    unsafe fn frame(&self, dc: HDC, protect: bool) {
        if let Some(r) = self.frame_bounds() {
            let mut rect = RECT {
                left: r.x,
                top: r.y,
                right: r.x + r.w,
                bottom: r.y + r.h,
            };
            SetDCBrushColor(dc, theme::ACCENT);
            FrameRect(dc, &rect, GetStockObject(DC_BRUSH));
            let inset = r.w > 3 && r.h > 3;
            if inset {
                SetDCBrushColor(dc, theme::BASE);
                InflateRect(&mut rect, -1, -1);
                FrameRect(dc, &rect, GetStockObject(DC_BRUSH));
            }
            // Erasing the previous frame must not punch holes in shared edges.
            if protect {
                let d = if inset { 2 } else { 1 };
                let (x, y) = (r.x, r.y);
                let (right, bottom) = (x + r.w, y + r.h);
                ExcludeClipRect(dc, x, y, right, y + d);
                ExcludeClipRect(dc, x, bottom - d, right, bottom);
                ExcludeClipRect(dc, x, y, x + d, bottom);
                ExcludeClipRect(dc, right - d, y, right, bottom);
            }
        }
    }
    unsafe fn outline(&mut self, dc: HDC, previous: Option<Area>) {
        let (x, y) = self.end;
        let i = ((y.min(self.r.h - 1) * self.r.w + x.min(self.r.w - 1)) * 4) as usize;
        let rgb = &self.shot.bytes()[i..i + 3];
        let label = if let Some(r) = self.bounds() {
            if let Some(idx) = self.hovered.filter(|_| self.window_mode(self.end)) {
                let name = &self.windows[idx].title;
                let name = if name.is_empty() { tr!(Window) } else { name };
                format!("{} × {}   ·   {}", r.w, r.h, name)
            } else {
                format!(
                    "{} × {}   ·   {}, {}   ·   #{:02X}{:02X}{:02X}",
                    r.w,
                    r.h,
                    x + self.r.x,
                    y + self.r.y,
                    rgb[2],
                    rgb[1],
                    rgb[0]
                )
            }
        } else if matches!(self.action, 4 | 5) {
            tr!(RecordTarget).to_owned()
        } else if self.action == 3 {
            tr!(PickHint).to_owned()
        } else {
            let task = match self.action {
                8 => tr!(SelectEditHint),
                10 => tr!(Exclude),
                _ => tr!(Region),
            };
            format!(
                "{}   ·   #{:02X}{:02X}{:02X}",
                tr!(Hint, task),
                rgb[2],
                rgb[1],
                rgb[0]
            )
        };
        let hint = match (self.action, self.hovered, self.previous) {
            _ if self.start.is_some() => "",
            (3, Some(_), _) => tr!(ConfirmHint),
            (4 | 5, Some(_), Some(_)) => tr!(RecordRepeat),
            (4 | 5, Some(_), _) => tr!(RecordTarget),
            (_, _, Some(_)) => tr!(ReuseHint),
            _ => "",
        };
        let numeric = self.start.is_some() && !self.window_mode(self.end);
        let (label, hint) = if numeric {
            label.split_once("   ·   ").unwrap_or((&label, hint))
        } else {
            (label.as_str(), hint)
        };
        let old = SelectObject(dc, self.font);
        let measure = |label: &str| {
            let text = wide(label);
            let mut size = SIZE::default();
            GetTextExtentPoint32W(dc, text.as_ptr(), text.len() as i32 - 1, &mut size);
            (text, size)
        };
        let (text, size) = measure(label);
        let sub = (!hint.is_empty()).then(|| measure(hint));
        let width = sub.as_ref().map_or(size.cx, |(_, s)| size.cx.max(s.cx));
        let second = sub.as_ref().map_or(0, |(_, s)| s.cy + 4);
        let w = (width + 24).min(size.cy.max(18) * 30).min(self.r.w);
        let h = (size.cy + second + 14).min(self.r.h);
        let mut monitor = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        let m = MonitorFromPoint(
            POINT {
                x: x + self.r.x,
                y: y + self.r.y,
            },
            MONITOR_DEFAULTTONEAREST,
        );
        if GetMonitorInfoW(m, &mut monitor) == 0 {
            monitor.rcMonitor.left = self.r.x;
            monitor.rcMonitor.top = self.r.y;
            monitor.rcMonitor.right = self.r.x + self.r.w;
            monitor.rcMonitor.bottom = self.r.y + self.r.h;
        }
        let r = monitor.rcMonitor;
        let w = w.min((r.right - r.left).max(1));
        let h = h.min((r.bottom - r.top).max(1));
        let left = place(x, w, r.left - self.r.x, r.right - self.r.x);
        let top = place(y, h, r.top - self.r.y, r.bottom - self.r.y);
        let b = self.hud;
        self.hud = RECT {
            left,
            top,
            right: left + w,
            bottom: top + h,
        };
        SelectObject(dc, old);
        let target = dc;
        let hover = self.start.is_none() && !self.window_mode(self.end) && previous.is_none();
        let mut dirty = self.hud;
        let joined = hover && IntersectRect(&mut RECT::default(), &b, &self.hud) != 0;
        if joined {
            UnionRect(&mut dirty, &b, &self.hud);
        }
        let (bw, bh) = (dirty.right - dirty.left, dirty.bottom - dirty.top);
        let (cw, ch) = self.badge.as_ref().map_or((0, 0), screen::Surface::size);
        if cw < bw || ch < bh {
            let scale = if hover { 2 } else { 1 };
            self.badge =
                screen::Surface::new(cw.max(bw).max(w * scale), ch.max(bh).max(h * scale)).ok();
        }
        let buffer = self.badge.as_ref().map_or(target, |surface| surface.dc);
        let restore = |dest, x, y, r: RECT| {
            BitBlt(
                dest,
                x,
                y,
                r.right - r.left,
                r.bottom - r.top,
                self.shot.dc,
                r.left,
                r.top,
                SRCCOPY,
            );
        };
        if hover && buffer != target {
            if joined {
                restore(buffer, 0, 0, dirty);
            }
        } else {
            // Keep the overlapping part visible until the replacement is ready.
            let saved = SaveDC(dc);
            if saved != 0 {
                ExcludeClipRect(dc, left, top, left + w, top + h);
                self.frame(dc, true);
            }
            if let Some(r) = previous {
                for (x, y, w, h) in [
                    (r.x, r.y, 2, r.h),
                    ((r.x + r.w - 2).max(0), r.y, 2, r.h),
                    (r.x, r.y, r.w, 2),
                    (r.x, (r.y + r.h - 2).max(0), r.w, 2),
                ] {
                    BitBlt(dc, x, y, w, h, self.shot.dc, x, y, SRCCOPY);
                }
            }
            restore(dc, b.left, b.top, b);
            if saved != 0 {
                RestoreDC(dc, saved);
            } else {
                self.frame(dc, false);
            }
        }
        let dc = buffer;
        let old = SelectObject(dc, self.font);
        let mut card = self.hud;
        if dc != target {
            OffsetRect(&mut card, -dirty.left, -dirty.top);
        }
        SetDCBrushColor(dc, theme::BASE);
        FillRect(dc, &card, GetStockObject(DC_BRUSH));
        SetDCBrushColor(dc, theme::ACCENT);
        let mut stripe = card;
        if i18n::rtl() {
            stripe.left = stripe.right - 3;
        } else {
            stripe.right = stripe.left + 3;
        }
        FillRect(dc, &stripe, GetStockObject(DC_BRUSH));
        SetBkMode(dc, TRANSPARENT as _);
        let rtl = i18n::rtl() && !numeric;
        let flags = DT_CENTER
            | DT_SINGLELINE
            | DT_VCENTER
            | DT_END_ELLIPSIS
            | DT_NOPREFIX
            | if rtl { DT_RTLREADING } else { 0 };
        let mut rect = card;
        InflateRect(&mut rect, -8, -7);
        rect.bottom -= second;
        SetTextColor(dc, theme::INK);
        DrawTextW(dc, text.as_ptr(), -1, &mut rect, flags);
        if let Some((line, _)) = sub {
            rect.top = rect.bottom + 4;
            rect.bottom += second;
            SetTextColor(dc, theme::ACCENT);
            DrawTextW(dc, line.as_ptr(), -1, &mut rect, flags);
        }
        SelectObject(dc, old);
        if dc != target {
            BitBlt(target, dirty.left, dirty.top, bw, bh, dc, 0, 0, SRCCOPY);
            if hover && !joined && b.right > b.left {
                restore(target, b.left, b.top, b);
            }
        }
    }
}
fn is_click(a: Pt, b: Pt) -> bool {
    a.0.abs_diff(b.0) <= 3 && a.1.abs_diff(b.1) <= 3
}
fn place(p: i32, size: i32, min: i32, max: i32) -> i32 {
    let pos = if p + size + 18 <= max {
        p + 18
    } else {
        p - size - 14
    };
    pos.clamp(min, (max - size).max(min))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn badge_on_negative_monitor() {
        assert_eq!(place(-2, 150, -1280, 0), -166);
        assert_eq!(place(-1279, 50, -1280, 0), -1261)
    }
    #[test]
    fn fast_crossings_keep_badge_on_monitor() {
        for x in [-1920, -1, 1919, 0, -40, 1800, -1900] {
            let left = if x < 0 { -1920 } else { 0 };
            let pos = place(x, 360, left, left + 1920);
            assert!(pos >= left && pos + 360 <= left + 1920);
        }
    }
    #[test]
    fn reversing_drag_preserves_shared_edge_and_restores_old_edge() {
        unsafe {
            let area = Area::between((0, 0), (1024, 512));
            let shot = screen::Surface::new(area.w, area.h).unwrap();
            let canvas = screen::Surface::new(area.w, area.h).unwrap();
            let background = 0x00345678;
            let rect = RECT {
                left: 0,
                top: 0,
                right: area.w,
                bottom: area.h,
            };
            for dc in [shot.dc, canvas.dc] {
                SetDCBrushColor(dc, background);
                FillRect(dc, &rect, GetStockObject(DC_BRUSH));
            }
            let mut view = View::for_test(null_mut(), area, shot);
            for end in [
                (10, 20),
                (55, 26),
                (18, 24),
                (25, 300),
                (250, 300),
                (15, 12),
            ] {
                let old = view.hud;
                view.end = end;
                view.outline(canvas.dc, None);
                let r = view.hud;
                for y in [r.top, r.bottom - 1] {
                    for x in [r.left, r.right - 1] {
                        assert!(matches!(
                            GetPixel(canvas.dc, x, y),
                            theme::BASE | theme::ACCENT
                        ));
                    }
                }
                if old.right > old.left && old.top < r.top {
                    assert_eq!(GetPixel(canvas.dc, old.left, old.top), background);
                }
            }
            view.start = Some((40, 20));
            view.end = (480, 420);
            view.outline(canvas.dc, None);
            assert!(view.hud.top > 60);
            assert_eq!(GetPixel(canvas.dc, 40, 60), theme::ACCENT);
            assert_eq!(GetPixel(canvas.dc, 479, 60), theme::ACCENT);

            let previous = view.frame_bounds();
            view.end = (300, 320);
            view.outline(canvas.dc, previous);
            assert!(view.hud.top > 60);
            assert_eq!(GetPixel(canvas.dc, 40, 60), theme::ACCENT);
            assert_eq!(GetPixel(canvas.dc, 479, 60), background);
            assert_eq!(GetPixel(canvas.dc, 299, 60), theme::ACCENT);

            if std::env::var_os("GLIMVO_PREVIEWS").is_some() {
                std::fs::create_dir_all("tmp").unwrap();
                let path = format!("tmp/selection-{}.png", std::process::id());
                let file = std::fs::File::create_new(path).unwrap();
                canvas.region(area).unwrap().png(file).unwrap();
            }
        }
    }
    #[test]
    fn recording_gesture() {
        assert!(is_click((0, 0), (2, 3)));
        assert!(!is_click((45, 50), (39, 51)))
    }
    #[test]
    fn frontmost_hit() {
        let item = |x| screen::Target {
            area: Area {
                x,
                y: 0,
                w: 80,
                h: 90,
            },
            title: String::new(),
            window: Default::default(),
        };
        let items = [item(0), item(40)];
        assert_eq!(screen::hit(&items, (60, 20)), Some(0));
        assert_eq!(screen::hit(&items, (80, 20)), Some(1));
        assert_eq!(screen::hit(&items, (120, 5)), None);
    }
}
