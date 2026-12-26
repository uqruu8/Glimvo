use super::*;
use i18n::Key;
use ui::Panel;
mod buffer;
mod draw;
mod layout;
mod movement;
mod skin;
pub(crate) use draw::tool_icon;
const ARROW: usize = 201;
const BOX: usize = 202;
const ELLIPSE: usize = 213;
const PEN: usize = 214;
const COLOR: usize = 216;
const WEIGHT: usize = 217;
const STEP: usize = 218;
const MOVE_HINT: usize = 219;

const INKS: &[(u32, Key)] = &[
    (theme::rgb(theme::ACCENT), Key::InkViolet),
    (0xe03146, Key::InkRed),
    (0x2372df, Key::InkBlue),
    (0x13885b, Key::InkGreen),
    (0, Key::InkBlack),
    (0xffffff, Key::InkWhite),
];
const WEIGHTS: &[(u32, Key)] = &[(1, Key::Fine), (3, Key::Regular), (6, Key::Bold)];

const SCALE: &[i32] = &[50, 75, 100, 125, 150, 200, 250, 300];
const OPACITY: &[i32] = &[15, 30, 45, 60, 75, 90];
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

fn pixelate(s: &mut Shot, r: Area, block: i32) {
    let Some(r) = r.clip(Area {
        x: 0,
        y: 0,
        w: s.w,
        h: s.h,
    }) else {
        return;
    };
    for y in (r.y..r.y + r.h).step_by(block as usize) {
        for x in (r.x..r.x + r.w).step_by(block as usize) {
            let w = block.min(r.x + r.w - x);
            let h = block.min(r.y + r.h - y);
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
    fn between(old: &Arc<Shot>, new: &Shot) -> Option<Self> {
        if old.w == new.w && old.h == new.h {
            let stride = old.w as usize * 4;
            let rows = old
                .data
                .chunks_exact(stride)
                .zip(new.data.chunks_exact(stride));
            let mut changed = rows.enumerate().filter(|(_, (a, b))| a != b);
            let (first, _) = changed.next()?;
            let last = changed.next_back().map_or(first, |(y, _)| y);
            let start = first * stride;
            let end = (last + 1) * stride;
            let mut bytes = Vec::new();
            if end - start < old.data.len() / 2 && bytes.try_reserve_exact(end - start).is_ok() {
                bytes.extend_from_slice(&old.data[start..end]);
                return Some(Self::Rows(start, bytes));
            }
        }
        Some(Self::Image(Arc::clone(old)))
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
    skin: Box<skin::Skin>,
    buffer: buffer::Buffer,
    renderer: draw::Renderer,
    stroke: Vec<draw::Point>,
    pub p: Panel,
    pub shot: Arc<Shot>,
    pub kind: &'static str,
    undo: std::collections::VecDeque<(Change, u32)>,
    redo: Vec<(Change, u32)>,
    step: u32,
    preview: Option<screen::Surface>,
    tool: usize,
    ink: usize,
    weight: usize,
    sizes: [usize; 4],
    wheel: i32,
    zoom: i32,
    offset: Pt,
    pan: Option<Pt>,
    last: Option<movement::Mark>,
    moving: bool,
    start: Option<Pt>,
    end: Pt,
}
impl Editor {
    unsafe fn panel() -> Result<Panel, String> {
        let p = Panel::new(tr!(Editor), 1024, 640, true)?;
        for (id, title) in [
            (ARROW, tr!(Arrow)),
            (BOX, tr!(Box)),
            (ELLIPSE, tr!(Ellipse)),
            (PEN, tr!(Pen)),
            (TEXT, tr!(Text)),
            (STEP, tr!(Step)),
            (HIGHLIGHT, tr!(Highlight)),
            (CROP, tr!(Crop)),
            (PIXEL, tr!(Pixelate)),
            (REDACT, tr!(Redact)),
            (COLOR, ""),
            (WEIGHT, ""),
            (UNDO, tr!(Undo)),
            (REDO, tr!(Redo)),
            (209, tr!(Pin)),
            (ui::CANCEL, tr!(Discard)),
            (ui::APPLY, tr!(Done)),
            (ui::MINIMIZE, ""),
            (ui::MAXIMIZE, ""),
            (ui::CLOSE, ""),
        ] {
            p.button(title, id, [0; 4])?;
        }
        p.control("STATIC", tr!(TextLabel), 215, 0, [0; 4])?;
        p.control("EDIT", "", LABEL as _, ES_AUTOHSCROLL as _, [0; 4])?;
        p.control("STATIC", "", 208, 0, [0; 4])?;
        p.control("STATIC", tr!(MoveHint), MOVE_HINT, 0, [0; 4])?;
        layout::arrange(&p, ARROW);
        ShowWindow(p.item(208), SW_HIDE);
        ShowWindow(p.item(215), SW_HIDE);
        ShowWindow(p.item(LABEL as _), SW_HIDE);
        theme::select(p.hwnd, ARROW, true);
        Ok(p)
    }
    pub unsafe fn translate(&mut self, show: bool) -> Result<(), String> {
        let p = Self::panel()?;
        p.follow(&self.p);
        layout::arrange(&p, ARROW);
        p.set(LABEL as _, &self.p.text(LABEL));
        theme::select(p.hwnd, ARROW, false);
        let buffer = buffer::Buffer::new(p.hwnd)?;
        let skin = skin::Skin::attach(&p)?;
        skin.ink.set(INKS[self.ink].0);
        self.skin = skin;
        self.buffer = buffer;
        self.p = p;
        self.preview = None;
        if show {
            self.p.show();
        }
        self.style_labels();
        self.history_buttons();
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
        let buffer = buffer::Buffer::new(p.hwnd)?;
        let skin = skin::Skin::attach(&p)?;
        let mut editor = Self {
            skin,
            buffer,
            renderer: draw::Renderer::new()?,
            stroke: vec![],
            p,
            shot,
            kind,
            undo: Default::default(),
            redo: vec![],
            step: 1,
            preview: None,
            tool: ARROW,
            ink: 0,
            weight: 1,
            sizes: [2; 4],
            wheel: 0,
            zoom: 0,
            offset: (0, 0),
            pan: None,
            last: None,
            moving: false,
            start: None,
            end: (0, 0),
        };
        editor.style_labels();
        editor.history_buttons();
        editor.paint()?;
        editor.p.show();
        Ok(editor)
    }
    #[cfg(test)]
    pub unsafe fn annotate_sample(&mut self) {
        let f = self.fit();
        let pt = |x: i32, y: i32| {
            let x = if i18n::rtl() { x } else { 792 - x };
            (f.x + x * f.w / 792, f.y + y * f.h / 504)
        };
        self.event(WM_COMMAND, STEP as _).unwrap();
        for (x, y) in [(386, 124), (386, 215)] {
            self.commit(pt(x, y), pt(x, y)).unwrap();
        }
        self.event(WM_COMMAND, ARROW as _).unwrap();
        self.ink = 2;
        self.style_labels();
        self.commit(pt(325, 337), pt(250, 238)).unwrap();
        self.paint().unwrap();
    }
    #[cfg(test)]
    pub unsafe fn check_controls(&mut self) {
        for tool in layout::TOOLS {
            self.event(WM_COMMAND, tool as _).unwrap();
            let mut rects = Vec::new();
            for id in layout::TOOLS.into_iter().chain([
                COLOR,
                WEIGHT,
                LABEL as usize,
                215,
                208,
                209,
                UNDO,
                REDO,
                ui::APPLY,
                ui::CANCEL,
            ]) {
                let h = self.p.item(id);
                if GetWindowLongW(h, GWL_STYLE) as u32 & WS_VISIBLE == 0 {
                    continue;
                }
                let mut rect = RECT::default();
                assert_ne!(GetWindowRect(h, &mut rect), 0);
                assert!(rect.right > rect.left && rect.bottom > rect.top);
                for (key, other) in &rects {
                    assert_eq!(
                        IntersectRect(&mut RECT::default(), &rect, other),
                        0,
                        "tool {tool}: {id} overlaps {key}"
                    );
                }
                rects.push((id, rect));
            }
        }
        self.event(WM_COMMAND, PIXEL as _).unwrap();
        self.sizes[0] = 4;
        self.style_labels();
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
        for (tool, ink, weight) in [
            (ARROW, 0, 1),
            (BOX, 1, 2),
            (ELLIPSE, 2, 0),
            (HIGHLIGHT, 4, 2),
            (PEN, 5, 2),
            (STEP, 0, 1),
        ] {
            self.ink = ink;
            self.weight = weight;
            self.style_labels();
            self.event(WM_COMMAND, tool as _).unwrap();
            self.event(WM_LBUTTONDOWN, packed(9, 11)).unwrap();
            self.event(WM_MOUSEMOVE, packed(41, 53)).unwrap();
            self.event(WM_MOUSEMOVE, packed(83, 67)).unwrap();
            let preview = frame();
            if tool == HIGHLIGHT {
                assert_eq!(self.line_width(), 3);
                assert_eq!(IsWindowVisible(self.p.item(COLOR)), 0);
            }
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
            if tool == BOX {
                assert_eq!(pixels[11 * 100 + 40], [0xe0, 0x31, 0x46]);
                assert_eq!(pixels[13 * 100 + 40], [0xe0, 0x31, 0x46]);
            }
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
            let pinned = Arc::clone(&self.shot);
            assert!(self.begin_move());
            self.start = Some((f.x + 25, f.y + 25));
            self.end = (f.x + 20, f.y + 30);
            self.paint().unwrap();
            let moved = colors(&frame());
            assert_ne!(moved, pixels);
            assert!(self.cancel_drag());
            assert_eq!(colors(&frame()), pixels);
            assert!(self.begin_move());
            self.finish_move((-5, 5)).unwrap();
            self.stroke.clear();
            self.paint().unwrap();
            assert_eq!(colors(&frame()), moved);
            assert_eq!(colors(&pinned), pixels);
            self.event(WM_COMMAND, UNDO as _).unwrap();
            assert_eq!(colors(&frame()), colors(&original));
            assert!(!self.begin_move());
        }
        self.ink = 0;
        self.weight = 1;
        self.style_labels();
    }
    #[cfg(test)]
    pub unsafe fn check_steps(&mut self) {
        let f = self.fit();
        let point = |x: i32, y: i32| (((f.y + y) << 16) | (f.x + x)) as isize;
        let before = self.shot.data.clone();
        self.event(WM_COMMAND, STEP as _).unwrap();
        self.event(WM_LBUTTONDOWN, point(50, 50)).unwrap();
        assert!(self.cancel_drag());
        assert_eq!(self.step, 1);
        for (x, y) in [(0, 0), (50, 50), (99, 99)] {
            self.event(WM_LBUTTONDOWN, point(x, y)).unwrap();
            self.event(WM_LBUTTONUP, point(x, y)).unwrap();
        }
        assert_eq!(self.step, 4);
        let marked = self.shot.data.clone();
        assert_ne!(before, marked);
        self.event(WM_COMMAND, UNDO as _).unwrap();
        assert_eq!(self.step, 3);
        self.event(WM_COMMAND, REDO as _).unwrap();
        assert_eq!(self.step, 4);
        assert_eq!(self.shot.data, marked);
        if std::env::var_os("GLIMVO_PREVIEWS").is_some() {
            let path = format!("tmp/steps-{}.png", std::process::id());
            self.shot
                .png(std::fs::File::create_new(path).unwrap())
                .unwrap();
        }
        for _ in 0..3 {
            self.event(WM_COMMAND, UNDO as _).unwrap();
        }
        assert_eq!(self.step, 1);
        assert_eq!(self.shot.data, before);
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
        for tool in [ARROW, BOX, ELLIPSE, PEN, CROP, TEXT, HIGHLIGHT, STEP] {
            self.event(WM_COMMAND, tool as _).unwrap();
            self.commit((f.x + 5, f.y + 5), (f.x + 60, f.y + 60))
                .unwrap();
            let applied = self.shot.data.clone();
            assert_ne!(applied, old);
            assert_ne!(IsWindowEnabled(self.p.item(UNDO)), 0);
            assert_eq!(IsWindowEnabled(self.p.item(REDO)), 0);
            self.event(WM_COMMAND, UNDO as _).unwrap();
            assert_eq!(self.shot.data, old);
            for other in layout::TOOLS {
                self.event(WM_COMMAND, other as _).unwrap();
                if let Some((slot, levels, _)) = self.adjustment() {
                    self.sizes[slot] = (self.sizes[slot] + 1) % levels.len();
                    self.style_labels();
                }
                assert_eq!(IsWindowEnabled(self.p.item(UNDO)), 0);
                assert_ne!(IsWindowEnabled(self.p.item(REDO)), 0);
            }
            self.event(WM_COMMAND, REDO as _).unwrap();
            assert_eq!(self.shot.data, applied);
            self.event(WM_COMMAND, UNDO as _).unwrap();
        }
        self.sizes = [2; 4];
        self.event(WM_COMMAND, PIXEL as _).unwrap();
        self.shot = Arc::new(self.shot.duplicate().unwrap());
        Arc::get_mut(&mut self.shot).unwrap().data[0] = 200;
        let clean = self.shot.data.clone();
        self.commit((f.x, f.y), (f.x + 40, f.y + 40)).unwrap();
        let mosaic = self.shot.data.clone();
        assert_ne!(mosaic, clean);
        self.event(WM_COMMAND, UNDO as _).unwrap();
        assert_eq!(self.shot.data, clean);
        self.commit((f.x + 10, f.y + 10), (f.x + 30, f.y + 30))
            .unwrap();
        assert!(self.undo.is_empty());
        assert_eq!(self.redo.len(), 1);
        self.sizes[0] = SCALE.len() - 1;
        self.event(WM_COMMAND, REDO as _).unwrap();
        assert_eq!(self.shot.data, mosaic);
        self.event(WM_COMMAND, UNDO as _).unwrap();
        self.sizes = [2; 4];
        let buffer = self.shot.data.as_ptr();
        self.event(WM_COMMAND, REDACT as _).unwrap();
        self.commit((f.x + 5, f.y + 5), (f.x + 60, f.y + 60))
            .unwrap();
        assert_eq!(buffer, self.shot.data.as_ptr());
        assert!(!self.begin_move());
        assert!(self.undo.is_empty() && self.redo.is_empty());
        for id in [UNDO, REDO] {
            assert_eq!(IsWindowEnabled(self.p.item(id)), 0);
            self.event(WM_COMMAND, id as _).unwrap();
        }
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
        let r = layout::canvas(r, self.p.scale);
        let ratio = ((r.right - r.left - 20).max(1) as f64 / self.shot.w as f64)
            .min((r.bottom - r.top - 16).max(1) as f64 / self.shot.h as f64)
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
            x: r.left + axis(r.right - r.left, w, self.offset.0),
            y: r.top + axis(r.bottom - r.top, h, self.offset.1),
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
            if m.wParam & 8 == 0 && WindowFromPoint(m.pt) == self.p.item(WEIGHT) {
                self.wheel += i32::from(step);
                let ticks = self.wheel / 120;
                self.wheel %= 120;
                if ticks != 0 {
                    let (value, len) = if let Some((slot, levels, _)) = self.adjustment() {
                        (&mut self.sizes[slot], levels.len())
                    } else {
                        (&mut self.weight, WEIGHTS.len())
                    };
                    *value = value.saturating_add_signed(ticks as isize).min(len - 1);
                    self.style_labels();
                }
                return Ok(true);
            }
            if m.wParam & 8 != 0 {
                let mut point = m.pt;
                ScreenToClient(self.p.hwnd, &mut point);
                if !layout::contains(&self.p, (point.x, point.y)) {
                    return Ok(false);
                }
                self.zoom_at(i32::from(step.signum()), (point.x, point.y));
            } else if self.zoom > 0 {
                self.shift(0, i32::from(step) * self.p.scale / 192);
            } else {
                return Ok(false);
            }
        } else if m.hwnd != self.p.item(LABEL as _)
            && (37..=40).contains(&m.wParam)
            && GetKeyState(VK_CONTROL as _) < 0
            && self.begin_move()
        {
            let delta = match m.wParam {
                37 => (-1, 0),
                38 => (0, -1),
                39 => (1, 0),
                _ => (0, 1),
            };
            self.finish_move(delta)?;
            self.stroke.clear();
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
            let r = layout::canvas(rect, self.p.scale);
            self.zoom_at(step, ((r.left + r.right) / 2, (r.bottom + r.top) / 2));
        } else if m.message == WM_KEYDOWN && matches!(m.wParam, 9 | 37..=40) {
            self.skin.focus_ring.set(true);
            return Ok(false);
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
        let client = rect;
        self.skin.paint_chrome(
            dc,
            client,
            self.p.scale,
            self.tool == TEXT,
            layout::text_field_rect(client, self.p.scale),
        );
        rect = layout::canvas(client, self.p.scale);
        if rect.bottom <= rect.top || rect.right <= rect.left {
            return Ok(());
        }
        let saved = SaveDC(dc);
        if saved == 0 {
            return Err(last());
        }
        IntersectClipRect(dc, rect.left, rect.top, rect.right, rect.bottom);
        let result = self.canvas(dc, rect);
        RestoreDC(dc, saved);
        result
    }
    unsafe fn canvas(&mut self, dc: HDC, rect: RECT) -> Result<(), String> {
        let f = self.fit();
        let render = |s: &Shot, dst: HDC, x, y| {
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
        let (x, y) = (f.x.max(rect.left), f.y.max(rect.top));
        let (w, h) = (
            f.w.min(rect.right - rect.left),
            f.h.min(rect.bottom - rect.top),
        );
        if self.start.is_none() {
            self.preview = None;
        } else if self.preview.as_ref().is_none_or(|p| p.size() != (w, h)) {
            let surface = screen::Surface::new(w, h);
            if self.moving {
                self.swap_background()?;
            }
            self.preview = surface
                .ok()
                .filter(|p| render(&self.shot, p.dc, f.x - x, f.y - y) > 0);
            if self.moving {
                self.swap_background()?;
                if self.preview.is_none() {
                    return Err(tr!(Canvas).into());
                }
            }
        }
        if let Some(buf) = &self.preview {
            if BitBlt(dc, x, y, w, h, buf.dc, 0, 0, SRCCOPY) == 0 {
                return Err(tr!(Canvas).into());
            }
        } else if render(&self.shot, dc, f.x, f.y) <= 0 {
            return Err(tr!(Canvas).into());
        }
        if let Some(a) = self.start {
            let saved = SaveDC(dc);
            if saved == 0 {
                return Err(last());
            }
            IntersectClipRect(dc, f.x, f.y, f.x + f.w, f.y + f.h);
            let width = self.line_width();
            let result = if self.moving {
                self.render_move(dc, f, self.delta(a, self.end, f))
                    .map(drop)
            } else {
                self.draw(dc, a, self.end, (width * f.w / self.shot.w).max(width), f)
            };
            RestoreDC(dc, saved);
            result?;
        }
        InvalidateRect(self.p.hwnd, null_mut(), 0);
        Ok(())
    }
    fn line_width(&self) -> i32 {
        match self.tool {
            ARROW | BOX | ELLIPSE | PEN => WEIGHTS[self.weight].0 as i32,
            TEXT => self.scaled_size(24),
            STEP => self.scaled_size(33),
            _ => 3,
        }
    }
    unsafe fn style_labels(&self) {
        self.skin.ink.set(INKS[self.ink].0);
        self.p
            .set(COLOR, &tr!(LineColor, i18n::text(INKS[self.ink].1)));
        let title = if let Some((slot, values, key)) = self.adjustment() {
            i18n::text(key).replacen("{}", &values[self.sizes[slot]].to_string(), 1)
        } else {
            tr!(LineWidth, i18n::text(WEIGHTS[self.weight].1))
        };
        self.p.set(WEIGHT, &title);
    }
    fn adjustment(&self) -> Option<(usize, &'static [i32], Key)> {
        match self.tool {
            PIXEL => Some((0, SCALE, Key::BlockSize)),
            TEXT => Some((1, SCALE, Key::ToolSize)),
            STEP => Some((2, SCALE, Key::ToolSize)),
            HIGHLIGHT => Some((3, OPACITY, Key::Opacity)),
            _ => None,
        }
    }
    fn scaled_size(&self, base: i32) -> i32 {
        let (slot, values, _) = self.adjustment().unwrap();
        (base * values[self.sizes[slot]] + 50) / 100
    }
    fn ink_color(&self) -> u32 {
        if self.tool == HIGHLIGHT {
            ((self.scaled_size(255) as u32) << 24) | 0xffdb46
        } else {
            INKS[self.ink].0
        }
    }
    unsafe fn choose_style(&self, id: usize, current: usize) -> Result<usize, String> {
        let options = if id == COLOR { INKS } else { WEIGHTS };
        let levels = if id == WEIGHT {
            self.adjustment()
        } else {
            None
        };
        let mut r = RECT::default();
        if GetWindowRect(self.p.item(id), &mut r) == 0 {
            return Err(last());
        }
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return Err(last());
        }
        let count = levels.map_or(options.len(), |(_, v, _)| v.len());
        for i in 0..count {
            let name = if let Some((_, v, _)) = levels {
                wide(&tr!(Percent, v[i]))
            } else {
                wide(i18n::text(options[i].1))
            };
            let flags = if i == current { MF_CHECKED } else { MF_STRING };
            if AppendMenuW(menu, flags, i + 1, name.as_ptr()) == 0 {
                let error = last();
                DestroyMenu(menu);
                return Err(error);
            }
        }
        let (x, flags) = if i18n::rtl() {
            (r.right, TPM_LAYOUTRTL | TPM_RIGHTALIGN)
        } else {
            (r.left, 0)
        };
        let choice = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | flags,
            x,
            r.bottom,
            0,
            self.p.hwnd,
            null_mut(),
        );
        DestroyMenu(menu);
        Ok((choice as usize).checked_sub(1).unwrap_or(current))
    }
    unsafe fn draw(&self, dc: HDC, a: Pt, b: Pt, width: i32, bounds: Area) -> Result<(), String> {
        if self.tool == STEP {
            draw::step(dc, b, self.step, width, bounds)
        } else if self.tool == TEXT {
            draw::text(dc, a, &self.p.text(LABEL), width, None)
        } else {
            self.renderer
                .shape(dc, self.tool, a, b, &self.stroke, (self.ink_color(), width))
        }
    }
    fn extend_stroke(&mut self, p: Pt) {
        if !self.moving
            && self.tool == PEN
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
        if !matches!(self.tool, TEXT | ARROW | PEN | STEP) && (r.w == 0 || r.h == 0) {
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
            self.history_buttons();
            self.last = None;
            return Ok(());
        }
        let mut mark = None;
        let mut next = match self.tool {
            CROP => self.shot.crop(r).ok_or(tr!(InvalidCrop))?,
            PIXEL => {
                let mut next = self.shot.duplicate()?;
                pixelate(&mut next, r, self.scaled_size(14));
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
                let base = self.line_width();
                let limit = match self.tool {
                    TEXT => 256,
                    STEP => 352,
                    _ => 32,
                };
                let width = (base * self.shot.w / f.w).clamp(base, limit);
                self.draw(
                    surf.dc,
                    a,
                    b,
                    width,
                    Area {
                        x: 0,
                        y: 0,
                        w: self.shot.w,
                        h: self.shot.h,
                    },
                )?;
                GdiFlush();
                mark = Some(movement::Mark {
                    tool: self.tool,
                    a,
                    b,
                    ink: self.ink_color(),
                    step: self.step,
                    width,
                    label: if self.tool == TEXT {
                        self.p.text(LABEL)
                    } else {
                        String::new()
                    },
                    stroke: std::mem::take(&mut self.stroke),
                    offset: (0, 0),
                });
                surf.region(Area {
                    x: 0,
                    y: 0,
                    w: self.shot.w,
                    h: self.shot.h,
                })?
            }
        };
        let Some(change) = Change::between(&self.shot, &next) else {
            return Ok(());
        };
        if self.tool == CROP {
            self.zoom = 0;
            self.offset = (0, 0);
        }
        self.last = mark;
        next.redacted |= self.shot.redacted;
        self.shot = Arc::new(next);
        self.redo.clear();
        self.undo.push_back((change, self.step));
        if self.tool == STEP {
            self.step = self.step.saturating_add(1);
        }
        while self.undo.len() > 10
            || self
                .undo
                .iter()
                .map(|(change, _)| change.bytes())
                .sum::<usize>()
                > 128 * 1024 * 1024
        {
            self.undo.pop_front();
        }
        self.history_buttons();
        Ok(())
    }
    unsafe fn history_buttons(&self) {
        for (id, available) in [(UNDO, !self.undo.is_empty()), (REDO, !self.redo.is_empty())] {
            let button = self.p.item(id);
            if (IsWindowEnabled(button) != 0) != available {
                if !available && GetFocus() == button {
                    SetFocus(self.p.hwnd);
                }
                EnableWindow(button, available as i32);
                InvalidateRect(button, null_mut(), 0);
            }
        }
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
        self.moving = false;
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
                ARROW..=TEXT | REDACT | HIGHLIGHT | ELLIPSE | PEN | STEP => {
                    theme::select(self.p.hwnd, self.tool, false);
                    self.tool = l as usize;
                    theme::select(self.p.hwnd, self.tool, true);
                    self.skin.set_tool(self.tool);
                    let label = match self.tool {
                        PIXEL => tr!(PixelHint),
                        CROP => tr!(CropHint),
                        REDACT => tr!(RedactHint),
                        HIGHLIGHT => tr!(HighlightHint),
                        STEP => tr!(StepHint),
                        _ => "",
                    };
                    self.wheel = 0;
                    self.style_labels();
                    layout::arrange(&self.p, self.tool);
                    self.p.set(208, label);
                    let text = self.tool == TEXT;
                    let style = matches!(self.tool, ARROW | BOX | ELLIPSE | PEN);
                    for (id, visible) in [
                        (LABEL as usize, text),
                        (215, text),
                        (208, !label.is_empty()),
                        (COLOR, style),
                        (WEIGHT, style || self.adjustment().is_some()),
                    ] {
                        ShowWindow(self.p.item(id), if visible { SW_SHOWNA } else { SW_HIDE });
                    }
                    if self.tool == TEXT && !cfg!(test) {
                        SetFocus(self.p.item(LABEL as _));
                    }
                }
                COLOR | WEIGHT => {
                    if l as usize == COLOR {
                        self.ink = self.choose_style(COLOR, self.ink)?;
                    } else if let Some((slot, _, _)) = self.adjustment() {
                        self.sizes[slot] = self.choose_style(WEIGHT, self.sizes[slot])?;
                    } else {
                        self.weight = self.choose_style(WEIGHT, self.weight)?;
                    }
                    self.style_labels();
                    return Ok(());
                }
                REDO => {
                    if let Some((next, step)) = self.redo.last_mut() {
                        next.swap(&mut self.shot)?;
                        self.last = None;
                        std::mem::swap(step, &mut self.step);
                        self.undo.push_back(self.redo.pop().unwrap());
                        self.history_buttons();
                    }
                }
                UNDO => {
                    if let Some((prev, step)) = self.undo.back_mut() {
                        prev.swap(&mut self.shot)?;
                        self.last = None;
                        std::mem::swap(step, &mut self.step);
                        self.redo.push(self.undo.pop_back().unwrap());
                        self.history_buttons();
                    }
                }
                ui::MINIMIZE => {
                    ShowWindow(self.p.hwnd, SW_MINIMIZE);
                    return Ok(());
                }
                ui::MAXIMIZE => {
                    ShowWindow(
                        self.p.hwnd,
                        if IsZoomed(self.p.hwnd) != 0 {
                            SW_RESTORE
                        } else {
                            SW_MAXIMIZE
                        },
                    );
                    return Ok(());
                }
                ui::CLOSE => {
                    PostMessageW(self.p.hwnd, WM_CLOSE, 0, 0);
                    return Ok(());
                }
                _ => return Ok(()),
            },
            WM_CAPTURECHANGED | WM_RBUTTONUP => {
                self.cancel_drag();
                return Ok(());
            }
            WM_LBUTTONDOWN if !layout::contains(&self.p, pt) => return Ok(()),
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
                if GetKeyState(VK_CONTROL as _) < 0 && !self.begin_move() {
                    return Ok(());
                }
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
                    let result = if self.moving {
                        self.finish_move(self.delta(a, bounded, f))
                    } else {
                        self.commit(a, bounded)
                    };
                    self.stroke.clear();
                    self.paint()?;
                    return result;
                }
            }
            WM_SIZE => {
                self.cancel_drag();
                let _ = self.skin.rescale(self.p.scale);
                layout::arrange(&self.p, self.tool);
                self.preview = None;
            }
            _ => return Ok(()),
        }
        self.paint()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tool_icons_stay_above_the_label() {
        unsafe {
            let _renderer = draw::Renderer::new().unwrap();
            for scale in [96, 120, 144, 192] {
                let side = 48 * scale / 96;
                let canvas = screen::Surface::new(side, side).unwrap();
                let r = RECT {
                    right: side,
                    bottom: side,
                    ..Default::default()
                };
                for id in [
                    ARROW, BOX, ELLIPSE, PEN, TEXT, STEP, HIGHLIGHT, PIXEL, REDACT, CROP,
                ] {
                    PatBlt(canvas.dc, 0, 0, side, side, BLACKNESS);
                    assert!(tool_icon(canvas.dc, id, r, theme::INK));
                    GdiFlush();
                    let mut count = 0;
                    for (i, pixel) in canvas.bytes().as_chunks::<4>().0.iter().enumerate() {
                        if pixel[..3] != [0; 3] {
                            let (x, y) = (i as i32 % side, i as i32 / side);
                            assert!(
                                (side / 4..3 * side / 4).contains(&x) && y < side / 2,
                                "{id} at {scale}: {x},{y}"
                            );
                            count += 1;
                        }
                    }
                    assert!(count > 0);
                }
            }
        }
    }
    #[test]
    fn stroke_choices_keep_the_original_defaults() {
        assert_eq!(INKS[0].0, theme::rgb(theme::ACCENT));
        assert_eq!(WEIGHTS[1].0, 3);
        assert!(WEIGHTS.windows(2).all(|pair| pair[0].0 < pair[1].0));
    }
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
        let mut change = Change::between(&old, &edited).unwrap();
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
    fn pixel_blocks_respect_strength_and_edges() {
        for block in [7, 14, 42] {
            let mut s = Shot {
                redacted: false,
                w: 45,
                h: 1,
                data: (0..45).flat_map(|x| [x, 0, 0, 0]).collect(),
            };
            pixelate(&mut s, Area::between((1, 0), (44, 1)), block);
            assert_eq!(s.data[0], 0);
            assert_eq!(s.data[4], (block as u8).div_ceil(2));
            assert_ne!(s.data[4], s.data[4 * (block as usize + 1)]);
            assert_eq!(s.data[44 * 4], 44);
        }
    }
    #[test]
    fn pixel_bounds() {
        let mut s = Shot {
            redacted: false,
            w: 3,
            h: 1,
            data: vec![0, 0, 4, 0, 200, 20, 6, 0, 8, 9, 10, 0],
        };
        pixelate(&mut s, Area::between((0, 0), (2, 1)), 14);
        assert_eq!(s.data, [100, 10, 5, 0, 100, 10, 5, 0, 8, 9, 10, 0]);
    }
}
