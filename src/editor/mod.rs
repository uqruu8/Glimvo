use super::*;
use ui::Panel;
mod buffer;
mod draw;
const ARROW: usize = 201;
const BOX: usize = 202;
const ELLIPSE: usize = 213;
const PEN: usize = 214;

const PIXEL: usize = 203;
const CROP: usize = 204;
const TEXT: usize = 205;
pub const UNDO: usize = 206;
const REDACT: usize = 210;
const HIGHLIGHT: usize = 211;
pub const REDO: usize = 212;

fn redact(s: &mut Shot, r: Area) {
    let Some(r) = r.clip(Area {
        x: 0,
        y: 0,
        w: s.w,
        h: s.h,
    }) else {
        return;
    };
    s.redacted = true;
    for y in r.y..r.y + r.h {
        let i = ((y * s.w + r.x) * 4) as usize;
        let row = &mut s.data[i..i + r.w as usize * 4];
        row.fill(0)
    }
}
const LABEL: i32 = 207;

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
enum Change {
    Image(Arc<Shot>),
    Rows(usize, Vec<u8>),
}

impl Change {
    fn between(old: Arc<Shot>, new: &Shot) -> Self {
        if old.w == new.w && old.h == new.h {
            let stride = old.w as usize * 4;
            let rows = old
                .data
                .chunks_exact(stride)
                .zip(new.data.chunks_exact(stride));
            let mut changed = rows.enumerate().filter(|(_, (a, b))| a != b);
            if let Some((first, _)) = changed.next() {
                let last = changed.next_back().map_or(first, |(y, _)| y);
                let start = first * stride;
                let end = (last + 1) * stride;
                let mut bytes = Vec::new();
                if end - start < old.data.len() / 2 && bytes.try_reserve_exact(end - start).is_ok()
                {
                    bytes.extend_from_slice(&old.data[start..end]);
                    return Self::Rows(start, bytes);
                }
            }
        }
        Self::Image(old)
    }

    fn bytes(&self) -> usize {
        match self {
            Self::Image(shot) => shot.data.len(),
            Self::Rows(_, bytes) => bytes.len(),
        }
    }

    fn swap(&mut self, current: &mut Arc<Shot>) -> Result<(), String> {
        match self {
            Self::Image(shot) => std::mem::swap(current, shot),
            Self::Rows(start, bytes) => {
                if Arc::get_mut(current).is_none() {
                    *current = Arc::new(current.duplicate()?);
                }
                let image = Arc::get_mut(current).ok_or(tr!(Canvas))?;
                image.data[*start..*start + bytes.len()].swap_with_slice(bytes);
            }
        }
        Ok(())
    }
}

pub struct Editor {
    buffer: buffer::Buffer,
    renderer: draw::Renderer,
    stroke: Vec<draw::Point>,
    pub p: Panel,
    pub shot: Arc<Shot>,
    pub kind: &'static str,
    undo: std::collections::VecDeque<Change>,
    redo: Vec<Change>,
    preview: Option<screen::Surface>,
    tool: usize,
    zoom: i32,
    offset: Pt,
    pan: Option<Pt>,
    start: Option<Pt>,
    end: Pt,
}
impl Editor {
    unsafe fn panel() -> Result<Panel, String> {
        let p = Panel::new(tr!(Editor), 904, 616, true)?;
        let mut x = 10;
        for (id, title, width) in [
            (ARROW, tr!(Arrow), 74),
            (BOX, tr!(Box), 66),
            (ELLIPSE, tr!(Ellipse), 80),
            (PEN, tr!(Pen), 61),
            (TEXT, tr!(Text), 68),
            (HIGHLIGHT, tr!(Highlight), 94),
            (PIXEL, tr!(Pixelate), 84),
            (REDACT, tr!(Redact), 86),
            (CROP, tr!(Crop), 71),
        ] {
            p.button(title, id, [x, 8, width, 32])?;
            x += width
                + if matches!(id, HIGHLIGHT | REDACT) {
                    11
                } else {
                    3
                };
        }
        for (id, title, x, width) in [
            (UNDO, tr!(Undo), 316, 72),
            (REDO, tr!(Redo), 393, 72),
            (209, tr!(Pin), 476, 66),
            (ui::CANCEL, tr!(Discard), 553, 89),
            (ui::APPLY, tr!(Done), 647, 87),
        ] {
            p.button(title, id, [x, 47, width, 32])?;
        }
        p.control("STATIC", tr!(TextLabel), 215, 0, [12, 53, 76, 24])?;
        p.control(
            "EDIT",
            "",
            LABEL as _,
            ES_AUTOHSCROLL as _,
            [90, 49, 214, 28],
        )?;
        p.control("STATIC", tr!(ArrowStart), 208, 0, [12, 53, 292, 25])?;
        ShowWindow(p.item(215), SW_HIDE);
        ShowWindow(p.item(LABEL as _), SW_HIDE);
        theme::select(p.hwnd, ARROW, true);
        Ok(p)
    }
    pub unsafe fn translate(&mut self, show: bool) -> Result<(), String> {
        let p = Self::panel()?;
        p.follow(&self.p);
        p.set(LABEL as _, &self.p.text(LABEL));
        theme::select(p.hwnd, ARROW, false);
        self.buffer = buffer::Buffer::new(p.hwnd)?;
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
        let mut editor = Self {
            buffer: buffer::Buffer::new(p.hwnd)?,
            renderer: draw::Renderer::new()?,
            stroke: vec![],
            p,
            shot,
            kind,
            undo: Default::default(),
            redo: vec![],
            preview: None,
            tool: ARROW,
            zoom: 0,
            offset: (0, 0),
            pan: None,
            start: None,
            end: (0, 0),
        };
        editor.paint()?;
        editor.p.show();
        Ok(editor)
    }
    #[cfg(test)]
    pub unsafe fn check_frames(&mut self) {
        let f = self.fit();
        let packed = |x: i32, y: i32| (((f.y + y) << 16) | (f.x + x)) as isize;
        let mut rect = RECT::default();
        GetClientRect(self.p.hwnd, &mut rect);
        let display = screen::Surface::new(rect.right, rect.bottom).unwrap();
        let hwnd = self.p.hwnd;
        let frame = || {
            SendMessageW(hwnd, WM_PRINTCLIENT, display.dc as _, PRF_CLIENT as _);
            GdiFlush();
            display.region(f).unwrap()
        };
        let original = frame();
        assert_eq!((original.w, original.h), (100, 100));
        for tool in [ARROW, BOX, ELLIPSE, HIGHLIGHT, PEN] {
            self.event(WM_COMMAND, tool as _).unwrap();
            self.event(WM_LBUTTONDOWN, packed(9, 11)).unwrap();
            self.event(WM_MOUSEMOVE, packed(41, 53)).unwrap();
            self.event(WM_MOUSEMOVE, packed(83, 67)).unwrap();
            let preview = frame();
            self.event(WM_LBUTTONUP, packed(83, 67)).unwrap();
            let committed = frame();
            let colors = |s: &Shot| {
                s.data
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .map(|p| [p[2], p[1], p[0]])
                    .collect::<Vec<_>>()
            };
            let pixels = colors(&committed);
            assert!(
                colors(&preview) == pixels,
                "preview and commit differ for {tool}"
            );
            let shades: std::collections::HashSet<_> = pixels.iter().collect();
            assert!(shades.len() > 2, "no partial edge pixels for {tool}");
            let png = clipboard::png(&self.shot).unwrap();
            let mut decoder = png::Decoder::new(std::io::Cursor::new(png))
                .read_info()
                .unwrap();
            let mut decoded = vec![0; pixels.len() * 3];
            decoder.next_frame(&mut decoded).unwrap();
            assert!(
                decoded == pixels.as_flattened(),
                "export differs for {tool}"
            );
            self.event(WM_COMMAND, UNDO as _).unwrap();
            assert_eq!(colors(&frame()), colors(&original));
        }
    }
    #[cfg(test)]
    pub unsafe fn exercise(&mut self) {
        let f = self.fit();
        let old = self.shot.data.clone();
        self.start = Some((f.x + 1, f.y + 1));
        self.end = (f.x + 45, f.y + 34);
        self.paint().unwrap();
        assert!(self.drawing());
        assert!(self.cancel_drag());
        assert!(!self.drawing());
        assert!(self.preview.is_none());
        assert_eq!(old, self.shot.data);
        SetWindowTextW(GetDlgItem(self.p.hwnd, LABEL), windows_sys::w!("أهلاً"));
        for tool in [ARROW, BOX, ELLIPSE, PEN, CROP, TEXT, HIGHLIGHT] {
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
        self.shot = Arc::new(Shot {
            redacted: false,
            w: 320,
            h: 4000,
            data: vec![33; 320 * 4000 * 4],
        });
        let fit = self.fit();
        let middle = (fit.x + fit.w / 2, fit.y + fit.h / 2);
        self.zoom_at(1, middle);
        let zoomed = self.fit();
        assert!(zoomed.h > fit.h);
        let down = MSG {
            hwnd: self.p.hwnd,
            message: WM_KEYDOWN,
            wParam: 40,
            ..Default::default()
        };
        assert!(self.navigate(&down).unwrap());
        assert_eq!(self.fit().y, zoomed.y - self.p.scale / 2);
        self.start = Some(middle);
        self.end = (middle.0 + 5, middle.1 + 5);
        self.paint().unwrap();
        assert!(self.preview.as_ref().unwrap().size().1 < zoomed.h);
        self.cancel_drag();
        self.zoom_at(0, middle);
        assert_eq!(self.fit(), fit);
    }
    unsafe fn fit(&self) -> Area {
        let mut r = RECT::default();
        GetClientRect(self.p.hwnd, &mut r);
        let top = ui::TOP * self.p.scale / 96;
        let ratio = ((r.right - 20).max(1) as f64 / self.shot.w as f64)
            .min((r.bottom - top - 16).max(1) as f64 / self.shot.h as f64)
            .min(1.);
        let ratio = (ratio * f64::from(1 << self.zoom)).min(4.);
        let w = (self.shot.w as f64 * ratio).round().max(1.) as i32;
        let h = (self.shot.h as f64 * ratio).round().max(1.) as i32;
        let axis = |space: i32, len: i32, offset: i32| {
            let gap = space - len;
            if gap >= 0 {
                gap / 2
            } else {
                (gap / 2 + offset).clamp(gap, 0)
            }
        };
        Area {
            x: axis(r.right, w, self.offset.0),
            y: top + axis(r.bottom - top, h, self.offset.1),
            w,
            h,
        }
    }
    unsafe fn shift(&mut self, dx: i32, dy: i32) {
        let old = self.fit();
        self.offset = (0, 0);
        let centered = self.fit();
        self.offset = (old.x + dx - centered.x, old.y + dy - centered.y);
    }

    unsafe fn zoom_at(&mut self, step: i32, point: Pt) {
        let old = self.fit();
        let level = if step == 0 {
            0
        } else {
            (self.zoom + step).clamp(0, 12)
        };
        if level == self.zoom {
            return;
        }
        let last = self.zoom;
        self.zoom = level;
        let next = self.fit();
        if step > 0 && (old.w, old.h) == (next.w, next.h) {
            self.zoom = last;
            return;
        }
        self.offset = (0, 0);
        if self.zoom != 0 {
            let f = self.fit();
            let anchor = |p: i32, start: i32, len: i32, size: i32| {
                p - (i64::from((p - start).clamp(0, len)) * i64::from(size) / i64::from(len)) as i32
            };
            self.offset = (
                anchor(point.0, old.x, old.w, f.w) - f.x,
                anchor(point.1, old.y, old.h, f.h) - f.y,
            );
        }
    }

    pub unsafe fn navigate(&mut self, m: &MSG) -> Result<bool, String> {
        if !matches!(m.message, WM_KEYDOWN | WM_MOUSEWHEEL)
            || self.drawing()
            || (m.hwnd != self.p.hwnd && IsChild(self.p.hwnd, m.hwnd) == 0)
        {
            return Ok(false);
        }
        if m.message == WM_MOUSEWHEEL {
            let step = (m.wParam >> 16) as i16;
            if step == 0 {
                return Ok(false);
            }
            if m.wParam & 8 != 0 {
                let mut point = m.pt;
                ScreenToClient(self.p.hwnd, &mut point);
                self.zoom_at(i32::from(step.signum()), (point.x, point.y));
            } else if self.zoom > 0 {
                self.shift(0, i32::from(step) * self.p.scale / 192);
            } else {
                return Ok(false);
            }
        } else if self.zoom > 0
            && m.hwnd != self.p.item(LABEL as _)
            && (37..=40).contains(&m.wParam)
        {
            let step = self.p.scale / 2;
            let (x, y) = match m.wParam {
                37 => (step, 0),
                38 => (0, step),
                39 => (-step, 0),
                _ => (0, -step),
            };
            self.shift(x, y);
        } else if GetKeyState(VK_CONTROL as _) < 0 {
            let step = match m.wParam {
                107 | 187 => 1,
                109 | 189 => -1,
                48 | 96 => 0,
                _ => return Ok(false),
            };
            let mut rect = RECT::default();
            GetClientRect(self.p.hwnd, &mut rect);
            self.zoom_at(
                step,
                (
                    rect.right / 2,
                    (rect.bottom + ui::TOP * self.p.scale / 96) / 2,
                ),
            );
        } else {
            return Ok(false);
        }
        self.paint()?;
        Ok(true)
    }

    unsafe fn paint(&mut self) -> Result<(), String> {
        let mut rect = RECT::default();
        GetClientRect(self.p.hwnd, &mut rect);
        if rect.right <= 0 || rect.bottom <= 0 {
            return Ok(());
        }
        let dc = self.buffer.begin(rect)?;
        let top = ui::TOP * self.p.scale / 96;
        SetDCBrushColor(dc, theme::BASE);
        FillRect(
            dc,
            &RECT {
                bottom: top,
                ..rect
            },
            GetStockObject(DC_BRUSH),
        );
        rect.top = top;
        SetDCBrushColor(dc, theme::SURFACE);
        FillRect(dc, &rect, GetStockObject(DC_BRUSH));
        let saved = SaveDC(dc);
        if saved == 0 {
            return Err(last());
        }
        IntersectClipRect(dc, 0, top, rect.right, rect.bottom);
        let result = self.canvas(dc, rect);
        RestoreDC(dc, saved);
        result
    }
    unsafe fn canvas(&mut self, dc: HDC, rect: RECT) -> Result<(), String> {
        let f = self.fit();
        let s = &self.shot;
        let render = |dst: HDC, x, y| {
            SetStretchBltMode(dst, HALFTONE);
            SetBrushOrgEx(dst, 0, 0, null_mut());
            StretchDIBits(
                dst,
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
            )
        };
        let (x, y) = (f.x.max(0), f.y.max(rect.top));
        let (w, h) = (f.w.min(rect.right), f.h.min(rect.bottom - rect.top));
        if self.start.is_none() {
            self.preview = None;
        } else if self.preview.as_ref().is_none_or(|p| p.size() != (w, h)) {
            self.preview = screen::Surface::new(w, h)
                .ok()
                .filter(|p| render(p.dc, f.x - x, f.y - y) > 0);
        }
        if let Some(buf) = &self.preview {
            if BitBlt(dc, x, y, w, h, buf.dc, 0, 0, SRCCOPY) == 0 {
                return Err(tr!(Canvas).into());
            }
        } else if render(dc, f.x, f.y) <= 0 {
            return Err(tr!(Canvas).into());
        }
        if let Some(a) = self.start {
            let saved = SaveDC(dc);
            if saved == 0 {
                return Err(last());
            }
            IntersectClipRect(dc, f.x, f.y, f.x + f.w, f.y + f.h);
            let result = self.draw(dc, a, self.end, (3 * f.w / self.shot.w).max(3));
            RestoreDC(dc, saved);
            result?;
        }
        InvalidateRect(self.p.hwnd, null_mut(), 0);
        Ok(())
    }
    unsafe fn draw(&self, dc: HDC, a: Pt, b: Pt, width: i32) -> Result<(), String> {
        if self.tool == TEXT {
            draw::text(dc, a, &self.p.text(LABEL), width)
        } else {
            self.renderer
                .shape(dc, self.tool, a, b, &self.stroke, width)
        }
    }
    fn extend_stroke(&mut self, p: Pt) {
        if self.tool == PEN
            && self.stroke.len() < 16384
            && self.stroke.last().is_none_or(|prev| (prev.X, prev.Y) != p)
        {
            self.stroke.push(draw::Point { X: p.0, Y: p.1 });
        }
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
        if !matches!(self.tool, TEXT | ARROW | PEN) && (r.w == 0 || r.h == 0) {
            return Ok(());
        }
        if self.tool == REDACT {
            let area = Area {
                w: r.w + right,
                h: r.h + bottom,
                ..r
            };
            if let Some(shot) = Arc::get_mut(&mut self.shot) {
                redact(shot, area);
            } else {
                let mut shot = self.shot.duplicate()?;
                redact(&mut shot, area);
                self.shot = Arc::new(shot);
            }
            self.preview = None;
            self.undo.clear();
            self.redo.clear();
            return Ok(());
        }
        let mut next = match self.tool {
            CROP => self.shot.crop(r).ok_or(tr!(InvalidCrop))?,
            PIXEL => {
                let mut next = self.shot.duplicate()?;
                pixelate(&mut next, r);
                next
            }
            _ => {
                if self.tool == TEXT && self.p.text(LABEL).trim().is_empty() {
                    return Err(tr!(EnterLabel).into());
                }
                let mut surf = screen::Surface::new(self.shot.w, self.shot.h)?;
                surf.load(&self.shot)?;
                for point in &mut self.stroke {
                    (point.X, point.Y) = coord((point.X, point.Y));
                }
                self.draw(surf.dc, a, b, (3 * self.shot.w / f.w).clamp(3, 32))?;
                GdiFlush();
                surf.region(Area {
                    x: 0,
                    y: 0,
                    w: self.shot.w,
                    h: self.shot.h,
                })?
            }
        };
        if self.tool == CROP {
            self.zoom = 0;
            self.offset = (0, 0);
        }
        next.redacted |= self.shot.redacted;
        let next = Arc::new(next);
        self.redo.clear();
        let old = std::mem::replace(&mut self.shot, next);
        self.undo.push_back(Change::between(old, &self.shot));
        while self.undo.len() > 10
            || self.undo.iter().map(Change::bytes).sum::<usize>() > 128 * 1024 * 1024
        {
            self.undo.pop_front();
        }
        Ok(())
    }
    pub fn drawing(&self) -> bool {
        self.start.is_some() || self.pan.is_some()
    }
    pub unsafe fn cancel_drag(&mut self) -> bool {
        if self.start.take().is_none() && self.pan.take().is_none() {
            return false;
        }
        if GetCapture() == self.p.hwnd {
            ReleaseCapture();
        }
        self.preview = None;
        self.stroke.clear();
        let _ = self.paint();
        true
    }
    pub unsafe fn event(&mut self, msg: u32, l: isize) -> Result<(), String> {
        let f = self.fit();
        let pt = (l as i16 as i32, (l >> 16) as i16 as i32);
        let bounded = (pt.0.clamp(f.x, f.x + f.w), pt.1.clamp(f.y, f.y + f.h));
        match msg {
            WM_COMMAND => match l as usize {
                ARROW..=TEXT | REDACT | HIGHLIGHT | ELLIPSE | PEN => {
                    theme::select(self.p.hwnd, self.tool, false);
                    self.tool = l as usize;
                    theme::select(self.p.hwnd, self.tool, true);
                    let label = match self.tool {
                        ARROW => tr!(ArrowHint),
                        BOX => tr!(BoxHint),
                        PIXEL => tr!(PixelHint),
                        CROP => tr!(CropHint),
                        TEXT => tr!(TextHint),
                        REDACT => tr!(RedactHint),
                        ELLIPSE => tr!(EllipseHint),
                        PEN => tr!(PenHint),
                        _ => tr!(HighlightHint),
                    };
                    self.p.set(208, label);
                    for id in [LABEL as usize, 215, 208] {
                        ShowWindow(
                            self.p.item(id),
                            if (id != 208) == (self.tool == TEXT) {
                                SW_SHOWNA
                            } else {
                                SW_HIDE
                            },
                        );
                    }
                    if self.tool == TEXT && !cfg!(test) {
                        SetFocus(self.p.item(LABEL as _));
                    }
                }
                REDO => {
                    if let Some(next) = self.redo.last_mut() {
                        next.swap(&mut self.shot)?;
                        self.undo.push_back(self.redo.pop().unwrap());
                    }
                }
                UNDO => {
                    if let Some(prev) = self.undo.back_mut() {
                        prev.swap(&mut self.shot)?;
                        self.redo.push(self.undo.pop_back().unwrap());
                    }
                }
                _ => return Ok(()),
            },
            WM_CAPTURECHANGED | WM_RBUTTONUP => {
                self.cancel_drag();
                return Ok(());
            }
            WM_LBUTTONDOWN if pt.1 < ui::TOP * self.p.scale / 96 => return Ok(()),
            WM_LBUTTONDOWN if self.zoom > 0 && GetKeyState(VK_SPACE as _) < 0 => {
                self.pan = Some(pt);
                SetCapture(self.p.hwnd);
            }
            WM_MOUSEMOVE if self.pan.is_some() => {
                let last = self.pan.replace(pt).unwrap();
                self.shift(pt.0 - last.0, pt.1 - last.1);
            }
            WM_LBUTTONDOWN if pt == bounded => {
                SetFocus(self.p.hwnd);
                self.start = Some(pt);
                self.end = pt;
                self.stroke.clear();
                self.extend_stroke(pt);
                SetCapture(self.p.hwnd);
            }
            WM_MOUSEMOVE if self.start.is_some() => {
                if self.end == bounded {
                    return Ok(());
                }
                self.end = bounded;
                self.extend_stroke(bounded);
            }
            WM_LBUTTONUP => {
                self.pan = None;
                ReleaseCapture();
                if let Some(a) = self.start.take() {
                    self.extend_stroke(bounded);
                    let result = self.commit(a, bounded);
                    self.stroke.clear();
                    self.paint()?;
                    return result;
                }
            }
            WM_SIZE => self.preview = None,
            _ => return Ok(()),
        }
        self.paint()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn undo_keeps_changed_rows_and_preserves_pins() {
        let old = Arc::new(Shot {
            redacted: true,
            w: 200,
            h: 2000,
            data: vec![0; 1_600_000],
        });
        let mut edited = old.duplicate().unwrap();
        edited.data[8000..9600].fill(1);
        let mut change = Change::between(old.clone(), &edited);
        assert_eq!(change.bytes(), 1600);
        let mut current = Arc::new(edited);
        let pin = current.clone();
        change.swap(&mut current).unwrap();
        assert_eq!(current.data, old.data);
        assert!(current.redacted);
        assert_eq!(pin.data[8000], 1);
        change.swap(&mut current).unwrap();
        assert_eq!(current.data, pin.data);
    }

    #[test]
    fn redaction_is_opaque_and_clipped() {
        let mut s = Shot {
            redacted: false,
            w: 3,
            h: 2,
            data: vec![245; 24],
        };
        redact(&mut s, Area::between((1, 1), (8, 4)));
        assert!(s.redacted && s.duplicate().unwrap().redacted);
        assert!(s.crop(Area::between((0, 0), (1, 1))).unwrap().redacted);
        assert_eq!(&s.data[..16], &[245; 16]);
        assert_eq!(&s.data[16..], &[0; 8]);
    }
    #[test]
    fn redacted_png_contains_only_black() {
        let mut s = Shot {
            redacted: false,
            w: 2,
            h: 1,
            data: vec![65, 91, 88, 255, 90, 25, 14, 255],
        };
        redact(&mut s, Area::between((2, 1), (0, 0)));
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
            redacted: false,
            w: 3,
            h: 1,
            data: vec![0, 0, 4, 0, 200, 20, 6, 0, 8, 9, 10, 0],
        };
        pixelate(&mut s, Area::between((0, 0), (2, 1)));
        assert_eq!(s.data, [100, 10, 5, 0, 100, 10, 5, 0, 8, 9, 10, 0]);
    }
}
