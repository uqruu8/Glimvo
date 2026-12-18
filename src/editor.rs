use super::*;
use ui::Panel;
const ARROW: usize = 201;

const PIXEL: usize = 203;
const CROP: usize = 204;
const TEXT: usize = 205;
pub const UNDO: usize = 206;
const REDACT: usize = 210;
const HIGHLIGHT: usize = 211;
pub const REDO: usize = 212;

fn mark(s: &mut Shot, r: Area, opaque: bool) {
    let Some(r) = r.clip(Area {
        x: 0,
        y: 0,
        w: s.w,
        h: s.h,
    }) else {
        return;
    };
    for y in r.y..r.y + r.h {
        let i = ((y * s.w + r.x) * 4) as usize;
        let row = &mut s.data[i..i + r.w as usize * 4];
        if opaque {
            row.fill(0)
        } else {
            for p in row.as_chunks_mut::<4>().0 {
                p[0] /= 3;
                p[1] = ((p[1] as u16 * 9) / 10) as u8;
            }
        }
    }
}
const LABEL: i32 = 207;
const COLOR: u32 = theme::ACCENT;

fn pixelate(s: &mut Shot, r: Area) {
    let Some(r) = r.clip(Area {
        x: 0,
        y: 0,
        w: s.w,
        h: s.h,
    }) else {
        return;
    };
    for y in (r.y..r.y + r.h).step_by(14) {
        for x in (r.x..r.x + r.w).step_by(14) {
            let w = 14.min(r.x + r.w - x);
            let h = 14.min(r.y + r.h - y);
            let mut sum = [0u32; 3];
            for row in y..y + h {
                let off = ((row * s.w + x) * 4) as usize;
                for p in s.data[off..off + w as usize * 4].as_chunks::<4>().0 {
                    for i in 0..3 {
                        sum[i] += p[i] as u32
                    }
                }
            }
            let color = sum.map(|n| (n / (w * h) as u32) as u8);
            for row in y..y + h {
                let off = ((row * s.w + x) * 4) as usize;
                for p in s.data[off..off + w as usize * 4].as_chunks_mut::<4>().0 {
                    p[..3].copy_from_slice(&color)
                }
            }
        }
    }
}
unsafe fn draw(dc: HDC, tool: usize, a: Pt, b: Pt, label: &str, width: i32) -> Result<(), String> {
    let pen = CreatePen(PS_SOLID, width, COLOR);
    if pen.is_null() {
        return Err(last());
    }
    let old = SelectObject(dc, pen);
    let brush = SelectObject(dc, GetStockObject(NULL_BRUSH));
    let mut ok = true;
    match tool {
        ARROW => {
            MoveToEx(dc, a.0, a.1, null_mut());
            LineTo(dc, b.0, b.1);
            let angle = ((a.1 - b.1) as f64).atan2((a.0 - b.0) as f64);
            for t in [angle - 0.48, angle + 0.48] {
                MoveToEx(dc, b.0, b.1, null_mut());
                LineTo(
                    dc,
                    b.0 + (t.cos() * width as f64 * 5.) as i32,
                    b.1 + (t.sin() * width as f64 * 5.) as i32,
                );
            }
        }
        TEXT => {
            let font = CreateFontW(
                -width * 8,
                0,
                0,
                0,
                700,
                0,
                0,
                0,
                DEFAULT_CHARSET as _,
                0,
                0,
                ANTIALIASED_QUALITY as _,
                0,
                windows_sys::w!("Segoe UI"),
            );
            if font.is_null() {
                ok = false;
            } else {
                let prev = SelectObject(dc, font);
                SetTextColor(dc, theme::INK);
                SetBkColor(dc, theme::SURFACE);
                let text = wide(label);
                if i18n::rtl() {
                    SetTextAlign(dc, TA_RTLREADING);
                }
                ok = !prev.is_null()
                    && TextOutW(dc, a.0, a.1, text.as_ptr(), text.len() as i32 - 1) != 0;
                SelectObject(dc, prev);
                DeleteObject(font);
            }
        }
        _ => {
            let r = Area::between(a, b);
            Rectangle(dc, r.x, r.y, r.x + r.w, r.y + r.h);
        }
    }
    SelectObject(dc, brush);
    SelectObject(dc, old);
    DeleteObject(pen);
    if ok {
        Ok(())
    } else {
        Err(tr!(DrawFailed).into())
    }
}
pub struct Editor {
    pub p: Panel,
    pub shot: Arc<Shot>,
    pub kind: &'static str,
    undo: std::collections::VecDeque<Arc<Shot>>,
    redo: Vec<Arc<Shot>>,
    preview: Option<screen::Surface>,
    tool: usize,
    start: Option<Pt>,
    end: Pt,
}
impl Editor {
    unsafe fn panel() -> Result<Panel, String> {
        let p = Panel::new(tr!(Editor), 904, 616, true)?;
        for (i, title) in [tr!(Arrow), tr!(Box), tr!(Pixelate), tr!(Crop), tr!(Text)]
            .iter()
            .enumerate()
        {
            p.button(title, ARROW + i, [10 + i as i32 * 80, 8, 76, 32])?;
        }
        p.button(tr!(Redact), REDACT, [410, 8, 76, 32])?;
        p.button(tr!(Highlight), HIGHLIGHT, [490, 8, 86, 32])?;
        p.button(tr!(Undo), UNDO, [580, 8, 73, 32])?;
        p.button(tr!(Redo), REDO, [657, 8, 77, 32])?;
        p.button(tr!(Discard), ui::CANCEL, [553, 47, 90, 32])?;
        p.button(tr!(Done), ui::APPLY, [647, 47, 87, 32])?;
        p.button(tr!(Pin), 209, [480, 47, 69, 32])?;
        p.control("STATIC", tr!(TextLabel), 0, 0, [12, 53, 76, 24])?;
        p.control(
            "EDIT",
            "",
            LABEL as _,
            ES_AUTOHSCROLL as _,
            [90, 49, 157, 28],
        )?;
        p.control("STATIC", tr!(ArrowStart), 208, 0, [254, 53, 224, 25])?;
        theme::select(p.hwnd, ARROW, true);
        Ok(p)
    }
    pub unsafe fn translate(&mut self, show: bool) -> Result<(), String> {
        let p = Self::panel()?;
        p.follow(&self.p);
        p.set(LABEL as _, &self.p.text(LABEL));
        theme::select(p.hwnd, ARROW, false);
        self.p = p;
        self.preview = None;
        if show {
            self.p.show();
        }
        self.event(WM_COMMAND, self.tool as _)
    }
    pub unsafe fn new(shot: Shot, kind: &'static str) -> Result<Self, String> {
        Self::shared(Arc::new(shot), kind)
    }
    pub unsafe fn shared(shot: Arc<Shot>, kind: &'static str) -> Result<Self, String> {
        if !shot.valid() {
            return Err(tr!(Canvas).into());
        }
        let p = Self::panel()?;
        p.show();
        Ok(Self {
            p,
            shot,
            kind,
            undo: Default::default(),
            redo: vec![],
            preview: None,
            tool: ARROW,
            start: None,
            end: (0, 0),
        })
    }
    #[cfg(test)]
    pub unsafe fn exercise(&mut self) {
        let f = self.fit();
        let old = self.shot.data.clone();
        self.start = Some((f.x + 1, f.y + 1));
        self.end = (f.x + 45, f.y + 34);
        self.paint();
        assert!(self.drawing());
        assert!(self.cancel_drag());
        assert!(!self.drawing());
        assert!(self.preview.is_none());
        assert_eq!(old, self.shot.data);
        SetWindowTextW(GetDlgItem(self.p.hwnd, LABEL), windows_sys::w!("أهلاً"));
        for tool in [ARROW, ARROW + 1, CROP, TEXT, HIGHLIGHT] {
            self.event(WM_COMMAND, tool as _).unwrap();
            self.commit((f.x + 5, f.y + 5), (f.x + 60, f.y + 60))
                .unwrap();
            assert_ne!(self.shot.data, old);
            self.event(WM_COMMAND, UNDO as _).unwrap();
            assert_eq!(self.shot.data, old);
            self.event(WM_COMMAND, REDO as _).unwrap();
            assert_ne!(self.shot.data, old);
            self.event(WM_COMMAND, UNDO as _).unwrap();
        }
        let buffer = self.shot.data.as_ptr();
        self.event(WM_COMMAND, REDACT as _).unwrap();
        self.commit((f.x + 5, f.y + 5), (f.x + 60, f.y + 60))
            .unwrap();
        assert_eq!(buffer, self.shot.data.as_ptr());
        assert!(self.undo.is_empty() && self.redo.is_empty());
        let pin = Arc::clone(&self.shot);
        self.commit((f.x + 61, f.y + 61), (f.x + 70, f.y + 70))
            .unwrap();
        assert_ne!(pin.data, self.shot.data);
        assert!(self.undo.is_empty() && self.redo.is_empty());
        self.event(WM_COMMAND, UNDO as _).unwrap();
        assert_ne!(self.shot.data, old);
    }
    unsafe fn fit(&self) -> Area {
        let mut r = RECT::default();
        GetClientRect(self.p.hwnd, &mut r);
        let top = ui::TOP * self.p.scale / 96;
        let ratio = ((r.right - 20).max(1) as f64 / self.shot.w as f64)
            .min((r.bottom - top - 16).max(1) as f64 / self.shot.h as f64)
            .min(1.);
        let w = (self.shot.w as f64 * ratio).round().max(1.) as i32;
        let h = (self.shot.h as f64 * ratio).round().max(1.) as i32;
        Area {
            x: (r.right - w) / 2,
            y: top + (r.bottom - top - h) / 2,
            w,
            h,
        }
    }
    unsafe fn paint(&mut self) {
        let dc = GetDC(self.p.hwnd);
        if dc.is_null() {
            return;
        }
        let mut rect = RECT::default();
        GetClientRect(self.p.hwnd, &mut rect);
        rect.top = ui::TOP * self.p.scale / 96;
        SetDCBrushColor(dc, theme::SURFACE);
        FillRect(dc, &rect, GetStockObject(DC_BRUSH));
        let f = self.fit();
        let s = &self.shot;
        if self.start.is_none() {
            self.preview = None
        }
        let render = |dc: HDC, x: i32, y: i32| {
            SetStretchBltMode(dc, HALFTONE);
            SetBrushOrgEx(dc, 0, 0, null_mut());
            StretchDIBits(
                dc,
                x,
                y,
                f.w,
                f.h,
                0,
                0,
                s.w,
                s.h,
                s.data.as_ptr().cast(),
                &screen::info(s.w, s.h),
                DIB_RGB_COLORS,
                SRCCOPY,
            );
        };
        if self.start.is_some()
            && self.preview.is_none()
            && let Ok(buf) = screen::Surface::new(f.w, f.h)
        {
            render(buf.dc, 0, 0);
            self.preview = Some(buf);
        }
        if let Some(buf) = &self.preview {
            BitBlt(dc, f.x, f.y, f.w, f.h, buf.dc, 0, 0, SRCCOPY);
        } else {
            render(dc, f.x, f.y)
        }
        if let Some(a) = self.start {
            let label = if self.tool == TEXT {
                self.p.text(LABEL)
            } else {
                String::new()
            };
            let _ = draw(dc, self.tool, a, self.end, &label, 3);
        }
        ReleaseDC(self.p.hwnd, dc);
    }
    unsafe fn commit(&mut self, a: Pt, b: Pt) -> Result<(), String> {
        let f = self.fit();
        let coord = |p: Pt| {
            (
                ((p.0 - f.x) as i64 * self.shot.w as i64 / f.w as i64) as i32,
                ((p.1 - f.y) as i64 * self.shot.h as i64 / f.h as i64) as i32,
            )
        };
        let fractional = |edge: i32, source: i32, preview: i32| {
            i32::from((i64::from(edge) * i64::from(source)) % i64::from(preview) != 0)
        };
        let right = fractional(a.0.max(b.0) - f.x, self.shot.w, f.w);
        let bottom = fractional(a.1.max(b.1) - f.y, self.shot.h, f.h);
        let (a, b) = (coord(a), coord(b));
        let r = Area::between(a, b);
        if self.tool != TEXT && self.tool != ARROW && (r.w == 0 || r.h == 0) {
            return Ok(());
        }
        if self.tool == REDACT {
            let area = Area {
                w: r.w + right,
                h: r.h + bottom,
                ..r
            };
            if let Some(shot) = Arc::get_mut(&mut self.shot) {
                mark(shot, area, true);
            } else {
                let mut shot = self.shot.duplicate()?;
                mark(&mut shot, area, true);
                self.shot = Arc::new(shot);
            }
            self.preview = None;
            self.undo.clear();
            self.redo.clear();
            return Ok(());
        }
        let next = match self.tool {
            HIGHLIGHT => {
                let mut next = self.shot.duplicate()?;
                mark(&mut next, r, false);
                next
            }
            CROP => self.shot.crop(r).ok_or(tr!(InvalidCrop))?,
            PIXEL => {
                let mut next = self.shot.duplicate()?;
                pixelate(&mut next, r);
                next
            }
            _ => {
                let label = self.p.text(LABEL);
                if self.tool == TEXT && label.trim().is_empty() {
                    return Err(tr!(EnterLabel).into());
                }
                let mut surf = screen::Surface::new(self.shot.w, self.shot.h)?;
                surf.load(&self.shot)?;
                draw(
                    surf.dc,
                    self.tool,
                    a,
                    b,
                    &label,
                    (3 * self.shot.w / f.w).clamp(3, 32),
                )?;
                GdiFlush();
                surf.region(Area {
                    x: 0,
                    y: 0,
                    w: self.shot.w,
                    h: self.shot.h,
                })?
            }
        };
        let next = Arc::new(next);
        self.redo.clear();
        self.undo.push_back(std::mem::replace(&mut self.shot, next));
        while self.undo.len() > 10
            || self.undo.iter().map(|s| s.data.len()).sum::<usize>() > 128 * 1024 * 1024
        {
            self.undo.pop_front();
        }
        Ok(())
    }
    pub fn drawing(&self) -> bool {
        self.start.is_some()
    }
    pub unsafe fn cancel_drag(&mut self) -> bool {
        if self.start.take().is_none() {
            return false;
        }
        if GetCapture() == self.p.hwnd {
            ReleaseCapture();
        }
        self.preview = None;
        self.paint();
        true
    }
    pub unsafe fn event(&mut self, msg: u32, l: isize) -> Result<(), String> {
        let f = self.fit();
        let pt = (l as i16 as i32, (l >> 16) as i16 as i32);
        let bounded = (pt.0.clamp(f.x, f.x + f.w), pt.1.clamp(f.y, f.y + f.h));
        match msg {
            WM_COMMAND => match l as usize {
                ARROW..=TEXT => {
                    theme::select(self.p.hwnd, self.tool, false);
                    self.tool = l as usize;
                    theme::select(self.p.hwnd, self.tool, true);
                    let label = [
                        tr!(ArrowHint),
                        tr!(BoxHint),
                        tr!(PixelHint),
                        tr!(CropHint),
                        tr!(TextHint),
                    ][self.tool - ARROW];
                    SetWindowTextW(GetDlgItem(self.p.hwnd, 208), wide(label).as_ptr());
                }
                REDACT | HIGHLIGHT => {
                    theme::select(self.p.hwnd, self.tool, false);
                    self.tool = l as usize;
                    theme::select(self.p.hwnd, self.tool, true);
                    let label = if self.tool == REDACT {
                        tr!(RedactHint)
                    } else {
                        tr!(HighlightHint)
                    };
                    SetWindowTextW(GetDlgItem(self.p.hwnd, 208), wide(label).as_ptr());
                }
                REDO => {
                    if let Some(next) = self.redo.pop() {
                        self.undo.push_back(std::mem::replace(&mut self.shot, next));
                    }
                }
                UNDO => {
                    if let Some(prev) = self.undo.pop_back() {
                        self.redo.push(std::mem::replace(&mut self.shot, prev));
                    }
                }
                _ => return Ok(()),
            },
            WM_CAPTURECHANGED | WM_RBUTTONUP => {
                self.cancel_drag();
                return Ok(());
            }
            WM_LBUTTONDOWN if pt == bounded => {
                SetFocus(self.p.hwnd);
                self.start = Some(pt);
                self.end = pt;
                SetCapture(self.p.hwnd);
            }
            WM_MOUSEMOVE if self.start.is_some() => self.end = bounded,
            WM_LBUTTONUP => {
                ReleaseCapture();
                if let Some(a) = self.start.take()
                    && let Err(e) = self.commit(a, bounded)
                {
                    self.paint();
                    return Err(e);
                }
            }
            WM_PAINT => {}
            WM_SIZE => self.preview = None,
            _ => return Ok(()),
        }
        self.paint();
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn redaction_is_opaque_and_clipped() {
        let mut s = Shot {
            w: 3,
            h: 2,
            data: vec![245; 24],
        };
        mark(&mut s, Area::between((1, 1), (8, 4)), true);
        assert_eq!(&s.data[..16], &[245; 16]);
        assert_eq!(&s.data[16..], &[0; 8]);
    }
    #[test]
    fn redacted_png_contains_only_black() {
        let mut s = Shot {
            w: 2,
            h: 1,
            data: vec![65, 91, 88, 255, 90, 25, 14, 255],
        };
        mark(&mut s, Area::between((2, 1), (0, 0)), true);
        let mut bytes = vec![];
        s.png(&mut bytes).unwrap();
        let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes))
            .read_info()
            .unwrap();
        let mut pixels = [123u8; 6];
        decoder.next_frame(&mut pixels).unwrap();
        assert_eq!(pixels, [0; 6]);
    }
    #[test]
    fn pixel_bounds() {
        let mut s = Shot {
            w: 3,
            h: 1,
            data: vec![0, 0, 4, 0, 200, 20, 6, 0, 8, 9, 10, 0],
        };
        pixelate(&mut s, Area::between((0, 0), (2, 1)));
        assert_eq!(s.data, [100, 10, 5, 0, 100, 10, 5, 0, 8, 9, 10, 0]);
    }
}
