use super::*;
use theme::rgb;
use windows_sys::Win32::{
    System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
    UI::Controls::{DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED, ODT_BUTTON},
};

#[derive(Clone, Copy)]
pub(crate) struct Palette {
    pub light: bool,
    pub base: u32,
    pub rail: u32,
    pub card: u32,
    pub line: u32,
    pub field: u32,
    pub button: u32,
    pub hover: u32,
    pub pressed: u32,
    pub ink: u32,
    pub muted: u32,
    pub warning: u32,
    pub accent: u32,
    pub solid: u32,
    pub tint: u32,
    pub on_accent: u32,
    pub off: u32,
}

fn system_is_light() -> bool {
    let mut value = 0u32;
    let mut size = size_of::<u32>() as u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            windows_sys::w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            windows_sys::w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut size,
        ) == ERROR_SUCCESS
            && value != 0
    }
}
pub(crate) fn blend(a: u32, b: u32, b_percent: u32) -> u32 {
    let channel = |shift: u32| {
        let x = (a >> shift) & 255;
        let y = (b >> shift) & 255;
        ((x * (100 - b_percent) + y * b_percent + 50) / 100) << shift
    };
    channel(0) | channel(8) | channel(16)
}
impl Palette {
    fn swatch(light: bool, accent: Accent) -> (u32, u32) {
        let (dark, dark_ink, light_fill, light_ink) = match accent {
            Accent::Violet => (0xAE97FF, 0xBDAAFF, 0x6E4BCC, 0x6034B5),
            Accent::Blue => (0x83B7F7, 0x93C4FF, 0x2264AE, 0x164E94),
            Accent::Mint => (0x73CBB6, 0x82D4C0, 0x117364, 0x125F55),
            Accent::Amber => (0xEDB66E, 0xF4C181, 0x98570D, 0x804908),
            Accent::Rose => (0xEC99B6, 0xF7A4C0, 0xAA3965, 0x942953),
            Accent::Crimson => (0xC63851, 0xFF98A9, 0xA3213B, 0x911D34),
        };
        if light {
            (rgb(light_fill), rgb(light_ink))
        } else {
            (rgb(dark), rgb(dark_ink))
        }
    }
    pub(crate) fn primary(self, hover: bool, down: bool) -> u32 {
        let towards = if self.on_accent == rgb(0xFFFFFF) {
            0
        } else {
            rgb(0xFFFFFF)
        };
        blend(
            self.solid,
            towards,
            if down {
                18
            } else if hover {
                9
            } else {
                0
            },
        )
    }
    pub(crate) fn new(look: Appearance) -> Self {
        let light = match look.scheme {
            Scheme::Dark => false,
            Scheme::Light => true,
            Scheme::System => system_is_light(),
        };
        let tone = |dark, bright| rgb(if light { bright } else { dark });
        let (solid, accent) = Self::swatch(light, look.accent);
        let base = tone(0x111113, 0xF7F7F8);
        Self {
            light,
            base,
            accent,
            solid,
            rail: tone(0x0C0C0E, 0xEFEFF2),
            card: tone(0x1B1B1F, 0xFFFFFF),
            line: tone(0x2A2A30, 0xE2E2E7),
            field: tone(0x141417, 0xF2F2F5),
            button: tone(0x25252B, 0xEAEAEF),
            hover: tone(0x2F2F37, 0xE0E0E7),
            pressed: tone(0x393942, 0xD5D5DE),
            ink: tone(0xF4F4F6, 0x18181B),
            muted: tone(0xA8A8B3, 0x55555F),
            warning: tone(0xFFC37B, 0xA75011),
            tint: blend(base, accent, 13),
            on_accent: if light || look.accent == Accent::Crimson {
                rgb(0xFFFFFF)
            } else {
                base
            },
            off: tone(0x6E6E78, 0x757580),
        }
    }
}

pub(crate) struct Font(pub HFONT);
impl Drop for Font {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.0);
        }
    }
}
pub(crate) struct Fonts {
    pub dpi: i32,
    pub heading: Font,
    pub brand: Font,
    pub regular: Font,
    pub medium: Font,
    pub small: Font,
    pub icon: Font,
}
impl Fonts {
    pub(crate) unsafe fn new(dpi: i32) -> Result<Self, String> {
        let font = |size: i32, weight, face| {
            let handle = CreateFontW(
                -size * dpi / 96,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET.into(),
                0,
                0,
                CLEARTYPE_QUALITY.into(),
                0,
                face,
            );
            if handle.is_null() {
                Err(tr!(Font).to_owned())
            } else {
                Ok(Font(handle))
            }
        };
        let ui = windows_sys::w!("Segoe UI");
        let semibold = windows_sys::w!("Segoe UI Semibold");
        Ok(Self {
            dpi,
            heading: font(25, 600, semibold)?,
            brand: font(20, 600, semibold)?,
            regular: font(15, 400, ui)?,
            medium: font(15, 600, semibold)?,
            small: font(14, 400, ui)?,
            icon: font(17, 400, windows_sys::w!("Segoe MDL2 Assets"))?,
        })
    }
}

pub(crate) unsafe fn apply_round_region(hwnd: HWND, dpi: i32) {
    let mut r = RECT::default();
    if GetClientRect(hwnd, &mut r) == 0 {
        return;
    }
    let radius = (12 * dpi / 96).max(4);
    let ellipse = (radius - 1).max(1) * 2;
    let region = CreateRoundRectRgn(1, 1, r.right, r.bottom, ellipse, ellipse);
    if !region.is_null() && SetWindowRgn(hwnd, region, 1) == 0 {
        DeleteObject(region);
    }
}

const ANIMATE_SLIDE: usize = 12;
const SLIDE_MS: f32 = 200.0;

#[derive(Clone, Copy)]
struct SlideAnim {
    from: f32,
    to: f32,
    start: std::time::Instant,
    settled: bool,
}
impl SlideAnim {
    fn done(val: f32) -> Self {
        Self {
            from: val,
            to: val,
            start: std::time::Instant::now(),
            settled: true,
        }
    }
    fn value(self, now: std::time::Instant) -> (f32, bool) {
        if (self.to - self.from).abs() < f32::EPSILON {
            return (self.to, false);
        }
        let elapsed = now.duration_since(self.start).as_secs_f32() * 1000.0;
        if elapsed >= SLIDE_MS {
            (self.to, false)
        } else {
            let t = (elapsed / SLIDE_MS).clamp(0.0, 1.0);
            let eased = 1.0 - (1.0 - t).powi(3);
            (self.from + (self.to - self.from) * eased, true)
        }
    }
}

#[derive(Clone, Copy)]
struct Group {
    slot: usize,
    first: usize,
    count: usize,
    y: i32,
    w: i32,
    h: i32,
}
fn group_for(id: usize) -> Group {
    match id {
        26..=27 => Group {
            slot: 7,
            first: 26,
            count: 2,
            y: CODEC_Y,
            w: OPTION_W,
            h: 32,
        },
        28..=29 => Group {
            slot: 8,
            first: 28,
            count: 2,
            y: FPS_Y,
            w: OPTION_W,
            h: 32,
        },
        70..=72 => Group {
            slot: 9,
            first: MODE,
            count: Appearance::SCHEMES.len(),
            y: 95,
            w: MODE_W,
            h: 34,
        },
        _ => Group {
            slot: 10,
            first: LANG,
            count: i18n::LANGUAGES.len(),
            y: 92,
            w: LANG_W,
            h: 32,
        },
    }
}

pub(super) struct Skin {
    pub page: Cell<Page>,
    pub pane: pane::Pane,
    owner: HWND,
    pub look: Cell<Appearance>,
    pub conflict: Cell<bool>,
    colors: Cell<Palette>,
    fonts: RefCell<Fonts>,
    corners: RefCell<rounded::Corners>,
    shadow: RefCell<shadow::Shadow>,
    slides: RefCell<[Option<SlideAnim>; 11]>,
    slide_timer: Cell<bool>,
    pub focus_ring: Cell<bool>,
    win11: bool,
    rtl: bool,
}
impl Skin {
    pub unsafe fn attach(panel: &Panel, look: Appearance) -> Result<Box<Self>, String> {
        let colors = Palette::new(look);
        let round_corners: u32 = 2; // DWMWCP_ROUND
        let win11 = windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(
            panel.hwnd,
            33, // DWMWA_WINDOW_CORNER_PREFERENCE
            (&raw const round_corners).cast(),
            size_of::<u32>() as _,
        ) >= 0;
        let skin = Box::new(Self {
            owner: panel.hwnd,
            pane: pane::Pane::new(panel.hwnd, panel.scale)?,
            page: Cell::new(Page::General),
            look: Cell::new(look),
            conflict: Cell::new(false),
            colors: Cell::new(colors),
            fonts: RefCell::new(Fonts::new(panel.scale)?),
            corners: RefCell::new(rounded::Corners::new(panel.scale)?),
            shadow: RefCell::new(shadow::Shadow::new()?),
            slides: RefCell::default(),
            slide_timer: Cell::new(false),
            focus_ring: Cell::new(false),
            win11,
            rtl: i18n::rtl(),
        });
        for hwnd in [panel.hwnd, skin.pane.body] {
            if SetWindowSubclass(hwnd, Some(subclass), 1, std::ptr::from_ref(&*skin) as usize) == 0
            {
                let e = last();
                skin.detach(panel.hwnd);
                return Err(e);
            }
        }
        if colors.light {
            theme::titlebar_mode(panel.hwnd, false);
        }
        if !win11 {
            apply_round_region(panel.hwnd, panel.scale);
        }
        SetWindowPos(
            panel.hwnd,
            null_mut(),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        Ok(skin)
    }
    pub unsafe fn detach(&self, hwnd: HWND) {
        self.pane.stop();
        if self.slide_timer.replace(false) {
            KillTimer(hwnd, ANIMATE_SLIDE);
        }
        RemoveWindowSubclass(self.pane.body, Some(subclass), 1);
        RemoveWindowSubclass(hwnd, Some(subclass), 1);
    }
    unsafe fn ensure_slide_timer(&self) {
        if !self.slide_timer.get()
            && IsWindowVisible(self.owner) != 0
            && SetTimer(self.owner, ANIMATE_SLIDE, 10, None) != 0
        {
            self.slide_timer.set(true);
        }
    }
    unsafe fn slide_value(&self, slot: usize, target: f32, animate: bool) -> f32 {
        let mut slots = self.slides.borrow_mut();
        let now = std::time::Instant::now();
        match slots[slot] {
            Some(anim) if (anim.to - target).abs() < f32::EPSILON => anim.value(now).0,
            Some(anim) if animate && IsWindowVisible(self.owner) != 0 => {
                let (from, _) = anim.value(now);
                slots[slot] = Some(SlideAnim {
                    from,
                    to: target,
                    start: now,
                    settled: (target - from).abs() < f32::EPSILON,
                });
                drop(slots);
                self.ensure_slide_timer();
                from
            }
            _ => {
                slots[slot] = Some(SlideAnim::done(target));
                target
            }
        }
    }
    fn slide_active(&self, slot: usize) -> Option<f32> {
        let anim = self.slides.borrow()[slot]?;
        let (val, active) = anim.value(std::time::Instant::now());
        active.then_some(val)
    }
    pub unsafe fn slide_to(&self, slot: usize, from: f32, to: f32) {
        let now = std::time::Instant::now();
        let current = self.slides.borrow()[slot].map_or(from, |a| a.value(now).0);
        let settled = (to - current).abs() < f32::EPSILON;
        self.slides.borrow_mut()[slot] = Some(SlideAnim {
            from: current,
            to,
            start: now,
            settled,
        });
        if !settled {
            self.ensure_slide_timer();
        }
    }
    pub fn set_slide(&self, slot: usize, value: f32) {
        self.slides.borrow_mut()[slot] = Some(SlideAnim::done(value));
    }
    unsafe fn sync_shadow(&self) {
        let c = self.colors.get();
        let style = shadow::ShadowStyle {
            dpi: self.fonts.borrow().dpi,
            nav_w: NAV_W,
            base: c.base,
            rail: c.rail,
            line: c.line,
            light: c.light,
            rtl: self.rtl,
            draw_edge: !self.win11,
        };
        self.shadow.borrow_mut().sync(self.owner, style);
    }
    pub unsafe fn change(&self, hwnd: HWND, look: Appearance) {
        self.look.set(look);
        let colors = Palette::new(look);
        if self.colors.replace(colors).light != colors.light {
            theme::titlebar_mode(hwnd, !colors.light);
        }
        if IsWindowVisible(hwnd) != 0 {
            self.sync_shadow();
        }
    }
    pub unsafe fn rescale(&self, dpi: i32) -> Result<(), String> {
        if self.fonts.borrow().dpi != dpi {
            self.corners.replace(rounded::Corners::new(dpi)?);
            self.fonts.replace(Fonts::new(dpi)?);
            if !self.win11 {
                apply_round_region(self.owner, dpi);
            }
            if IsWindowVisible(self.owner) != 0 {
                self.sync_shadow();
            }
        }
        Ok(())
    }
    unsafe fn draw(&self, hwnd: HWND, dc: HDC, item: Option<&DRAWITEMSTRUCT>) {
        if dc.is_null() {
            return;
        }
        let saved = SaveDC(dc);
        if saved == 0 {
            return;
        }
        SelectObject(dc, GetStockObject(DC_BRUSH));
        SelectObject(dc, GetStockObject(DC_PEN));
        SetBkMode(dc, TRANSPARENT as _);
        let mut rect = RECT::default();
        if let Some(i) = item {
            rect = i.rcItem;
        } else {
            GetClientRect(hwnd, &mut rect);
        }
        let canvas = Canvas {
            dc,
            rect,
            rtl: self.rtl,
            colors: self.colors.get(),
            fonts: &self.fonts.borrow(),
            corners: &self.corners,
        };
        if let Some(i) = item {
            canvas.button(i, self);
        } else if hwnd == self.pane.body {
            canvas.card(hwnd, self.owner, self.page.get(), self);
        } else {
            canvas.chrome(self.page.get(), self.pane.thumb(), self);
        }
        RestoreDC(dc, saved);
    }
}
unsafe extern "system" fn subclass(
    hwnd: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    data: usize,
) -> isize {
    let skin = &*(data as *const Skin);
    if hwnd == skin.owner && skin.pane.event(msg, w, l) {
        return 0;
    }
    match msg {
        WM_COMMAND if hwnd == skin.pane.body => SendMessageW(skin.owner, msg, w, l),
        WM_PARENTNOTIFY if (w & 0xffff) == WM_LBUTTONDOWN as usize => {
            skin.focus_ring.set(false);
            DefSubclassProc(hwnd, msg, w, l)
        }
        WM_TIMER if hwnd == skin.owner && w == ANIMATE_SLIDE => {
            let now = std::time::Instant::now();
            let dpi = skin.fonts.borrow().dpi;
            let mut client = RECT::default();
            GetClientRect(skin.owner, &mut client);
            let bounds = |[x, y, w, h]: [i32; 4]| {
                let [mut sx, sy, sw, sh] = ui::scaled([x, y, w, h], dpi);
                if skin.rtl {
                    sx = client.right - sx - sw;
                }
                RECT {
                    left: sx,
                    top: sy,
                    right: sx + sw,
                    bottom: sy + sh,
                }
            };
            let mut active = false;
            let mut dirty = [false; 11];
            {
                let mut slides = skin.slides.borrow_mut();
                for (slot, entry) in slides.iter_mut().enumerate() {
                    let Some(anim) = entry else { continue };
                    if anim.settled {
                        continue;
                    }
                    dirty[slot] = true;
                    if anim.value(now).1 {
                        active = true;
                    } else {
                        anim.settled = true;
                    }
                }
            }
            for (slot, changed) in dirty.into_iter().enumerate() {
                if !changed {
                    continue;
                }
                match slot {
                    0..=5 => {
                        let child = GetDlgItem(skin.pane.body, (20 + slot) as _);
                        if !child.is_null() {
                            RedrawWindow(
                                child,
                                null_mut(),
                                null_mut(),
                                RDW_INVALIDATE | RDW_UPDATENOW,
                            );
                        }
                    }
                    6 => {
                        let r = bounds([14, CARD_TOP, NAV_W - 28, Page::ALL.len() as i32 * 44]);
                        RedrawWindow(
                            skin.owner,
                            &r,
                            null_mut(),
                            RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_UPDATENOW,
                        );
                    }
                    _ => {
                        let g = group_for(match slot {
                            7 => 26,
                            8 => 28,
                            9 => MODE,
                            _ => LANG,
                        });
                        let total = g.count as i32 * g.w + (g.count as i32 - 1) * SEGMENT_GAP;
                        let r = bounds([EDGE - total, g.y, total, g.h]);
                        RedrawWindow(
                            skin.pane.body,
                            &r,
                            null_mut(),
                            RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_UPDATENOW,
                        );
                    }
                }
            }
            if !active && skin.slide_timer.replace(false) {
                KillTimer(hwnd, ANIMATE_SLIDE);
            }
            0
        }
        WM_SIZE if hwnd == skin.owner && w != SIZE_MINIMIZED as usize => {
            let dpi = skin.fonts.borrow().dpi;
            skin.pane.resize(dpi);
            if !skin.win11 {
                apply_round_region(hwnd, dpi);
            }
            if IsWindowVisible(hwnd) != 0 {
                skin.sync_shadow();
            }
            0
        }
        WM_SHOWWINDOW if hwnd == skin.owner => {
            if w != 0 {
                skin.sync_shadow();
                skin.shadow.borrow().show(true);
                let now = std::time::Instant::now();
                if skin
                    .slides
                    .borrow()
                    .iter()
                    .flatten()
                    .any(|a| !a.settled && a.value(now).1)
                    && !skin.slide_timer.get()
                    && SetTimer(hwnd, ANIMATE_SLIDE, 10, None) != 0
                {
                    skin.slide_timer.set(true);
                }
            } else {
                skin.shadow.borrow().show(false);
            }
            0
        }
        WM_WINDOWPOSCHANGED if hwnd == skin.owner && l != 0 => {
            let wp = &*(l as *const WINDOWPOS);
            if wp.flags & SWP_HIDEWINDOW != 0 {
                skin.shadow.borrow().show(false);
            } else if IsWindowVisible(hwnd) != 0 {
                if wp.flags & SWP_NOSIZE == 0 {
                    skin.sync_shadow();
                } else {
                    skin.shadow.borrow().move_behind(hwnd, wp.x, wp.y);
                }
                if wp.flags & SWP_SHOWWINDOW != 0 {
                    skin.shadow.borrow().show(true);
                }
            }
            DefSubclassProc(hwnd, msg, w, l)
        }
        WM_NCCALCSIZE if hwnd == skin.owner && w != 0 => 0,
        WM_GETMINMAXINFO if hwnd == skin.owner && l != 0 => {
            let dpi = ui::monitor(hwnd).map_or_else(|| skin.fonts.borrow().dpi, |(_, dpi)| dpi);
            let limits = &mut *(l as *mut MINMAXINFO);
            let width = SETTINGS_W * dpi / 96;
            limits.ptMinTrackSize = POINT {
                x: width,
                y: ui::MIN_SETTINGS_H * dpi / 96,
            };
            limits.ptMaxTrackSize = POINT {
                x: width,
                y: SETTINGS_H * dpi / 96,
            };
            0
        }
        WM_NCHITTEST if hwnd == skin.owner => {
            let mut pt = POINT {
                x: l as i16 as i32,
                y: (l >> 16) as i16 as i32,
            };
            ScreenToClient(hwnd, &mut pt);
            let mut client = RECT::default();
            GetClientRect(hwnd, &mut client);
            let dpi = skin.fonts.borrow().dpi;
            let edge = 6 * dpi / 96;
            if pt.y < edge {
                HTTOP as _
            } else if pt.y >= client.bottom - edge {
                HTBOTTOM as _
            } else if pt.y < CARD_TOP * dpi / 96
                || if skin.rtl {
                    pt.x > client.right - NAV_W * dpi / 96
                } else {
                    pt.x < NAV_W * dpi / 96
                }
            {
                HTCAPTION as _
            } else {
                HTCLIENT as _
            }
        }
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = BeginPaint(hwnd, &mut ps);
            skin.draw(hwnd, dc, None);
            EndPaint(hwnd, &ps);
            0
        }
        WM_PRINTCLIENT => {
            skin.draw(hwnd, w as _, None);
            0
        }
        WM_DRAWITEM if l != 0 => {
            let item = &*(l as *const DRAWITEMSTRUCT);
            if item.CtlType != ODT_BUTTON {
                return DefSubclassProc(hwnd, msg, w, l);
            }
            skin.draw(hwnd, item.hDC, Some(item));
            1
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORBTN => {
            let dc = w as HDC;
            let child = l as HWND;
            let c = skin.colors.get();
            if GetDlgCtrlID(child) == 56 {
                let mut owner_rect = RECT::default();
                GetClientRect(skin.owner, &mut owner_rect);
                let mut r = RECT::default();
                GetClientRect(child, &mut r);
                let mut pos = r;
                MapWindowPoints(child, skin.owner, (&raw mut pos).cast(), 2);
                glassy(
                    dc,
                    r,
                    c.base,
                    c.light,
                    -pos.top,
                    owner_rect.bottom - pos.top,
                );
                SetBkMode(dc, TRANSPARENT as _);
                SetTextColor(dc, c.warning);
                return GetStockObject(HOLLOW_BRUSH) as _;
            }
            let (bg, ink) = match GetDlgCtrlID(l as _) {
                43 => (c.card, c.muted),
                _ => (c.field, c.ink),
            };
            SetBkColor(dc, bg);
            SetTextColor(dc, ink);
            SetDCBrushColor(dc, bg);
            GetStockObject(DC_BRUSH) as _
        }
        WM_SETTINGCHANGE if hwnd == skin.owner && skin.look.get().scheme == Scheme::System => {
            skin.change(hwnd, skin.look.get());
            RedrawWindow(
                hwnd,
                null_mut(),
                null_mut(),
                RDW_INVALIDATE | RDW_ALLCHILDREN,
            );
            DefSubclassProc(hwnd, msg, w, l)
        }
        _ => DefSubclassProc(hwnd, msg, w, l),
    }
}

pub(crate) unsafe fn glassy(
    dc: HDC,
    rect: RECT,
    base: u32,
    light: bool,
    top_y: i32,
    bottom_y: i32,
) {
    let opposite = if light { rgb(0x000000) } else { rgb(0xFFFFFF) };
    let sheen = blend(base, opposite, 4);
    let (top_color, bottom_color) = if light { (base, sheen) } else { (sheen, base) };
    let span = (bottom_y - top_y).max(1);
    let at = |y: i32| {
        let pct = ((y - top_y).clamp(0, span) * 100 / span) as u32;
        blend(top_color, bottom_color, pct)
    };
    let c0 = at(rect.top);
    let c1 = at(rect.bottom);
    let vertex = |x: i32, y: i32, color: u32| TRIVERTEX {
        x,
        y,
        Red: ((color & 255) as u16) << 8,
        Green: (((color >> 8) & 255) as u16) << 8,
        Blue: (((color >> 16) & 255) as u16) << 8,
        Alpha: 0,
    };
    let mut vertices = [
        vertex(rect.left, rect.top, c0),
        vertex(rect.right, rect.bottom, c1),
    ];
    let mut mesh = GRADIENT_RECT {
        UpperLeft: 0,
        LowerRight: 1,
    };
    if GdiGradientFill(
        dc,
        vertices.as_mut_ptr(),
        2,
        (&raw mut mesh).cast(),
        1,
        GRADIENT_FILL_RECT_V,
    ) == 0
    {
        SetDCBrushColor(dc, base);
        FillRect(dc, &rect, GetStockObject(DC_BRUSH));
    }
}

struct Canvas<'a> {
    dc: HDC,
    rect: RECT,
    rtl: bool,
    colors: Palette,
    fonts: &'a Fonts,
    corners: &'a RefCell<rounded::Corners>,
}

impl Canvas<'_> {
    fn px(&self, value: i32) -> i32 {
        value * self.fonts.dpi / 96
    }
    fn bounds(&self, [x, y, w, h]: [i32; 4]) -> RECT {
        let [mut x, y, w, h] = ui::scaled([x, y, w, h], self.fonts.dpi);
        if self.rtl {
            x = self.rect.right - x - w
        }
        RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        }
    }
    unsafe fn fill(&self, rect: RECT, color: u32) {
        SetDCBrushColor(self.dc, color);
        FillRect(self.dc, &rect, GetStockObject(DC_BRUSH));
    }
    unsafe fn glassy(&self, rect: RECT, base: u32, top_y: i32, bottom_y: i32) {
        glassy(self.dc, rect, base, self.colors.light, top_y, bottom_y);
    }
    unsafe fn round(&self, rect: RECT, radius: i32, fill: u32, edge: u32) {
        self.corners
            .borrow_mut()
            .draw(self.dc, rect, self.px(radius), fill, edge);
    }
    unsafe fn line(&self, y: i32) {
        let mut r = self.bounds([INSET, y, EDGE - INSET, 1]);
        r.bottom = r.top + 1;
        self.fill(r, self.colors.line);
    }
    unsafe fn text(&self, text: &str, area: RECT, font: &Font, color: u32, align: u32) {
        let mut rect = area;
        SelectObject(self.dc, font.0);
        SetTextColor(self.dc, color);
        let mut flags = DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS;
        flags |= if self.rtl {
            match align {
                DT_LEFT => DT_RIGHT | DT_RTLREADING,
                DT_RIGHT => DT_LEFT,
                _ => align,
            }
        } else {
            align
        };
        DrawTextW(self.dc, wide(text).as_ptr(), -1, &mut rect, flags);
    }
    unsafe fn label(&self, text: &str, area: [i32; 4]) {
        self.text(
            text,
            self.bounds(area),
            &self.fonts.medium,
            self.colors.ink,
            DT_LEFT,
        );
    }
    unsafe fn logo(&self, x: i32, y: i32) {
        let r = self.bounds([x, y, 32, 32]);
        let icon = LoadIconW(GetModuleHandleW(null_mut()), icon::APP);
        DrawIconEx(
            self.dc,
            r.left,
            r.top,
            icon,
            r.right - r.left,
            r.bottom - r.top,
            0,
            null_mut(),
            DI_NORMAL,
        );
        self.text(
            tr!(IdleTip),
            self.bounds([x + 43, y - 4, 110, 40]),
            &self.fonts.brand,
            self.colors.ink,
            DT_LEFT,
        );
    }
    unsafe fn chrome(&self, page: Page, thumb: Option<RECT>, skin: &Skin) {
        let c = self.colors;
        let f = self.fonts;
        self.glassy(self.rect, c.base, 0, self.rect.bottom);
        self.glassy(
            self.bounds([0, 0, NAV_W, SETTINGS_H]),
            c.rail,
            0,
            self.rect.bottom,
        );
        self.fill(self.bounds([NAV_W - 1, 0, 1, SETTINGS_H]), c.line);
        if let Some(pos) = skin.slide_active(6) {
            let mut r = self.bounds([14, CARD_TOP, NAV_W - 28, 38]);
            let step = ui::scaled([0, CARD_TOP + 44, 0, 0], f.dpi)[1]
                - ui::scaled([0, CARD_TOP, 0, 0], f.dpi)[1];
            let dy = (pos * step as f32).round() as i32;
            r.top += dy;
            r.bottom += dy;
            self.round(r, 10, c.tint, c.tint);
        }
        self.logo(24, 22);
        let mut version = self.bounds([28, 0, 140, 36]);
        version.top = self.rect.bottom - self.px(56);
        version.bottom += version.top;
        self.text(
            concat!("v", env!("CARGO_PKG_VERSION")),
            version,
            &f.small,
            c.muted,
            DT_LEFT,
        );
        let heading = page.title();
        self.text(
            heading,
            self.bounds([CONTENT, 16, 300, 48]),
            &f.heading,
            c.ink,
            DT_LEFT,
        );
        if let Some(thumb) = thumb {
            let color = blend(c.muted, c.accent, 55);
            self.round(thumb, 4, color, color);
        }
    }
    unsafe fn pill(&self, y: i32, h: i32) {
        let c = self.colors;
        self.round(
            self.bounds([CONTENT, y, END - CONTENT, h]),
            10,
            c.card,
            c.card,
        );
    }
    unsafe fn slide_pill(&self, g: Group, skin: &Skin) {
        let Some(pos) = skin.slide_active(g.slot) else {
            return;
        };
        let c = self.colors;
        let x0 = EDGE - g.count as i32 * g.w - (g.count as i32 - 1) * SEGMENT_GAP;
        let mut r = self.bounds([x0, g.y, g.w, g.h]);
        let step = self.px(g.w + SEGMENT_GAP);
        let dx = (pos * step as f32).round() as i32 * if self.rtl { -1 } else { 1 };
        r.left += dx;
        r.right += dx;
        let fill = c.primary(false, false);
        self.round(r, 8, fill, fill);
    }
    unsafe fn card(&self, hwnd: HWND, owner: HWND, page: Page, skin: &Skin) {
        let c = self.colors;
        let f = self.fonts;
        let mut owner_rect = RECT::default();
        GetClientRect(owner, &mut owner_rect);
        let mut pos = RECT::default();
        GetClientRect(hwnd, &mut pos);
        MapWindowPoints(hwnd, owner, (&raw mut pos).cast(), 2);
        self.glassy(self.rect, c.base, -pos.top, owner_rect.bottom - pos.top);
        match page {
            Page::General => {
                self.pill(80, 56);
                self.label(tr!(Language), [INSET, 80, 146, 56]);
                if i18n::LANGUAGES.len() <= 4 {
                    self.slide_pill(group_for(LANG), skin);
                }
                self.pill(144, 98);
                self.label(tr!(Folder), [INSET, 156, 260, 32]);
                self.pill(250, 138);
                self.label(tr!(Template), [INSET, 262, 220, 30]);
                for (i, y) in INPUT_Y.into_iter().enumerate() {
                    let active = GetFocus() == GetDlgItem(hwnd, 11 + i as i32);
                    self.round(
                        self.bounds([INSET, y, EDGE - INSET, 36]),
                        8,
                        c.field,
                        if active { c.accent } else { c.field },
                    );
                }
                self.text(
                    tr!(FilenameExample),
                    self.bounds([INSET, 348, 74, 26]),
                    &f.small,
                    c.muted,
                    DT_LEFT,
                );
            }
            Page::Capture => {
                self.pill(CODEC_Y - 7, 46);
                self.label(tr!(Codec), [INSET, CODEC_Y, 230, 32]);
                if record::hevc_available() {
                    self.slide_pill(group_for(26), skin);
                } else {
                    self.text(
                        "H.264",
                        self.bounds([EDGE - 110, CODEC_Y, 110, 32]),
                        &f.medium,
                        c.ink,
                        DT_RIGHT,
                    );
                }
                self.pill(FPS_Y - 7, 46);
                self.label(tr!(Rate), [INSET, FPS_Y, 230, 32]);
                self.slide_pill(group_for(28), skin);
            }
            Page::Shortcuts => {
                for (i, name) in [
                    tr!(Region),
                    tr!(Desktop),
                    tr!(WindowShortcut),
                    tr!(Video),
                    tr!(Gif),
                ]
                .into_iter()
                .enumerate()
                {
                    let y = CARD_TOP + i as i32 * ROW;
                    self.pill(y, 58);
                    self.label(name, [INSET, y, 260, 58]);
                }
            }
            Page::Appearance => {
                self.pill(80, 64);
                self.label(tr!(Theme), [INSET, 80, 186, 64]);
                self.slide_pill(group_for(MODE), skin);
                self.pill(152, 72);
                self.label(tr!(Accent), [INSET, 152, 196, 72]);
            }
            Page::Privacy => {
                self.pill(CARD_TOP + 62, 156);
                for (i, note) in [tr!(HistoryNote), tr!(CloudNote), tr!(WindowNote)]
                    .into_iter()
                    .enumerate()
                {
                    let y = CARD_TOP + 62 + i as i32 * 52;
                    if i > 0 {
                        self.line(y);
                    }
                    self.text(
                        note,
                        self.bounds([INSET, y, EDGE - INSET, 52]),
                        &f.regular,
                        c.muted,
                        DT_LEFT,
                    );
                }
            }
            Page::About => {
                self.pill(80, 64);
                self.logo(INSET, 96);
                for (i, (key, value)) in [
                    (tr!(Version), env!("CARGO_PKG_VERSION")),
                    (tr!(Developer), "uqruu8"),
                    (tr!(License), env!("CARGO_PKG_LICENSE")),
                    (tr!(Privacy), tr!(LocalOnly)),
                ]
                .into_iter()
                .enumerate()
                {
                    let y = 152 + i as i32 * 58;
                    self.pill(y, 50);
                    self.label(key, [INSET, y, 170, 50]);
                    self.text(
                        value,
                        self.bounds([EDGE - 282, y, 282, 50]),
                        &f.regular,
                        c.muted,
                        DT_RIGHT,
                    );
                }
            }
        }
    }
}

impl Canvas<'_> {
    unsafe fn button(&self, item: &DRAWITEMSTRUCT, skin: &Skin) {
        let c = self.colors;
        let f = self.fonts;
        let id = item.CtlID as usize;
        let focus = (item.itemState & ODS_FOCUS != 0) && skin.focus_ring.get();
        let down = item.itemState & ODS_SELECTED != 0;
        let hover = GetWindowLongPtrW(item.hwndItem, GWLP_USERDATA) & 2 != 0;
        let selected = theme::selected(item.hwndItem);
        let w = (self.rect.right * 96 + f.dpi / 2) / f.dpi;
        let h = (self.rect.bottom * 96 + f.dpi / 2) / f.dpi;
        let mut buf = [0u16; 128];
        let n = GetWindowTextW(item.hwndItem, buf.as_mut_ptr(), buf.len() as _);
        let label = String::from_utf16_lossy(&buf[..n as usize]);
        let bg = match id {
            60..=65 => c.rail,
            20..=25 | APPLY | CANCEL | CLOSE | RESET | RESET_LOOK => c.base,
            _ => c.card,
        };
        if matches!(
            id,
            60..=65 | 20..=25 | APPLY | CANCEL | CLOSE | RESET | RESET_LOOK
        ) {
            let mut owner_rect = RECT::default();
            GetClientRect(skin.owner, &mut owner_rect);
            let mut pos = RECT::default();
            GetClientRect(item.hwndItem, &mut pos);
            MapWindowPoints(item.hwndItem, skin.owner, (&raw mut pos).cast(), 2);
            self.glassy(self.rect, bg, -pos.top, owner_rect.bottom - pos.top);
        } else {
            self.fill(self.rect, bg);
        }
        let state = |normal| {
            if down {
                c.pressed
            } else if hover {
                c.hover
            } else {
                normal
            }
        };
        let border = |fill| if focus { c.accent } else { fill };
        match id {
            CLOSE => {
                self.text(
                    "\u{e8bb}",
                    self.rect,
                    &f.icon,
                    if down {
                        c.accent
                    } else if hover || focus {
                        c.ink
                    } else {
                        c.muted
                    },
                    DT_CENTER,
                );
            }
            60..=65 => {
                let i = id - NAV;
                let active = skin.page.get().tab() == id;
                let pos = skin.slide_value(6, skin.page.get() as usize as f32, false);
                let moving = (pos - skin.page.get() as usize as f32).abs() > 0.02;
                let step = ui::scaled([0, CARD_TOP + 44, 0, 0], f.dpi)[1]
                    - ui::scaled([0, CARD_TOP, 0, 0], f.dpi)[1];
                let dy = ((pos - i as f32) * step as f32).round() as i32;
                let cov = (1.0 - (pos - i as f32).abs() * 44.0 / h as f32).clamp(0.0, 1.0);
                if (hover || down || focus) && cov < 0.99 {
                    let fill = state(bg);
                    self.round(self.rect, 10, fill, border(fill));
                }
                if cov > 0.0 {
                    let fill = if !moving && active && hover && !down {
                        blend(c.tint, c.accent, 9)
                    } else {
                        c.tint
                    };
                    let pill_rect = RECT {
                        left: self.rect.left,
                        top: self.rect.top + dy,
                        right: self.rect.right,
                        bottom: self.rect.bottom + dy,
                    };
                    self.round(
                        pill_rect,
                        10,
                        fill,
                        if active && !moving {
                            border(fill)
                        } else {
                            fill
                        },
                    );
                }
                let pct = (cov * 100.0 + 0.5) as u32;
                let ink = if hover || focus {
                    c.ink
                } else {
                    blend(c.muted, c.ink, pct)
                };
                let icon_ink = blend(ink, c.accent, pct);
                let icon = [
                    "\u{e713}", "\u{e722}", "\u{e765}", "\u{e790}", "\u{e72e}", "\u{e946}",
                ][i];
                self.text(
                    icon,
                    self.bounds([12, 0, 26, h]),
                    &f.icon,
                    icon_ink,
                    DT_CENTER,
                );
                self.text(
                    &label,
                    self.bounds([47, 0, w - 60, h]),
                    if active { &f.medium } else { &f.regular },
                    ink,
                    DT_LEFT,
                );
                if id == Page::Shortcuts.tab() && skin.conflict.get() {
                    self.round(
                        self.bounds([w - 16, h / 2 - 3, 6, 6]),
                        3,
                        c.warning,
                        c.warning,
                    );
                }
            }
            20..=25 => {
                let p = skin.slide_value(id - 20, if selected { 1.0 } else { 0.0 }, true);
                let pct = (p * 100.0 + 0.5) as u32;
                let fill = if down {
                    blend(c.card, c.accent, 10)
                } else if hover {
                    blend(c.card, c.ink, 5)
                } else {
                    c.card
                };
                self.round(self.rect, 10, fill, border(fill));
                self.label(&label, [24, 0, w - 102, h]);
                let track = blend(c.off, c.primary(hover, down), pct);
                let x = w - 68;
                let y = (h - 24) / 2;
                self.round(self.bounds([x, y, 44, 24]), 12, track, track);
                let size = if down {
                    16
                } else if hover {
                    20
                } else {
                    18
                };
                let cx = self.px(x + 12) + (self.px(20) as f32 * p).round() as i32;
                let cy = self.px(y + 12);
                let thumb_r = self.px(size / 2);
                let thumb_rect = if self.rtl {
                    RECT {
                        left: self.rect.right - cx - thumb_r,
                        top: cy - thumb_r,
                        right: self.rect.right - cx + thumb_r,
                        bottom: cy + thumb_r,
                    }
                } else {
                    RECT {
                        left: cx - thumb_r,
                        top: cy - thumb_r,
                        right: cx + thumb_r,
                        bottom: cy + thumb_r,
                    }
                };
                let thumb = blend(rgb(0xFFFFFF), c.on_accent, pct);
                self.round(thumb_rect, size / 2, thumb, thumb);
            }
            26..=29 | 70..=72 | 80..=83 => {
                let g = group_for(id);
                let idx = id - g.first;
                let target = if (MODE..LANG).contains(&id) {
                    skin.look.get().scheme as usize
                } else {
                    let parent = GetParent(item.hwndItem);
                    (0..g.count)
                        .find(|&j| theme::selected(GetDlgItem(parent, (g.first + j) as _)))
                        .unwrap_or(idx)
                };
                let active = idx == target;
                let pos = skin.slide_value(g.slot, target as f32, true);
                let moving = (pos - target as f32).abs() > 0.02;
                let step = self.px(g.w + SEGMENT_GAP);
                let dx_px = ((pos - idx as f32) * step as f32).round() as i32
                    * if self.rtl { -1 } else { 1 };
                let cov = (1.0
                    - (pos - idx as f32).abs() * (g.w + SEGMENT_GAP) as f32 / g.w as f32)
                    .clamp(0.0, 1.0);
                let base_fill = state(c.button);
                self.round(self.rect, 8, base_fill, border(base_fill));
                if cov > 0.0 {
                    let fill = c.primary(!moving && hover && active, !moving && down && active);
                    let pill_rect = RECT {
                        left: self.rect.left + dx_px,
                        top: self.rect.top,
                        right: self.rect.right + dx_px,
                        bottom: self.rect.bottom,
                    };
                    self.round(
                        pill_rect,
                        8,
                        fill,
                        if !moving && focus && active {
                            c.ink
                        } else {
                            fill
                        },
                    );
                }
                let text_ink = blend(c.ink, c.on_accent, (cov * 100.0 + 0.5) as u32);
                self.text(&label, self.rect, &f.medium, text_ink, DT_CENTER);
            }
            74..=79 => {
                let value = Appearance::ACCENTS[id - COLOR];
                let active = skin.look.get().accent == value;
                let (color, ring) = Palette::swatch(c.light, value);
                let diameter = if down {
                    24
                } else if hover {
                    30
                } else {
                    28
                };
                let circle = |size| self.bounds([(w - size) / 2, (h - size) / 2, size, size]);
                if active || focus {
                    self.round(
                        circle(38),
                        19,
                        if focus { c.ink } else { ring },
                        if focus { c.ink } else { ring },
                    );
                    self.round(circle(34), 17, c.card, c.card);
                }
                self.round(circle(diameter), diameter / 2, color, color);
                if active {
                    self.text("\u{e73e}", self.rect, &f.icon, c.on_accent, DT_CENTER);
                }
            }
            50..=54 => {
                let unavailable = label.starts_with('!');
                let fill = state(if selected { c.tint } else { c.button });
                let edge = if unavailable {
                    c.warning
                } else if selected || focus {
                    c.accent
                } else {
                    fill
                };
                self.round(self.rect, 8, fill, edge);
                if unavailable {
                    let badge = self.bounds([10, h / 2 - 9, 18, 18]);
                    self.round(badge, 9, c.warning, c.warning);
                    self.text("!", badge, &f.medium, c.base, DT_CENTER);
                }
                let area = if unavailable {
                    self.bounds([32, 0, w - 42, h])
                } else {
                    self.rect
                };
                let name = label.trim_start_matches('!').trim_start();
                self.text(
                    name,
                    area,
                    &f.medium,
                    if selected { c.accent } else { c.ink },
                    DT_CENTER,
                );
            }
            _ => {
                let primary = id == APPLY;
                let chip = (40..=42).contains(&id);
                let fill = if primary {
                    c.primary(hover, down)
                } else {
                    state(if chip { c.tint } else { c.button })
                };
                let color = if primary {
                    c.on_accent
                } else if chip {
                    c.accent
                } else {
                    c.ink
                };
                self.round(
                    self.rect,
                    8,
                    fill,
                    if primary && focus {
                        c.ink
                    } else {
                        border(fill)
                    },
                );
                if matches!(id, RESET | RESET_LOOK) {
                    self.text(
                        "\u{e72c}",
                        self.bounds([10, 0, 20, h]),
                        &f.icon,
                        c.muted,
                        DT_CENTER,
                    );
                    self.text(
                        &label,
                        self.bounds([32, 0, w - 38, h]),
                        &f.small,
                        color,
                        DT_CENTER,
                    );
                } else {
                    self.text(
                        &label,
                        self.rect,
                        if chip { &f.small } else { &f.medium },
                        color,
                        DT_CENTER,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contrast(a: u32, b: u32) -> f64 {
        let luminance = |color: u32| {
            let component = |shift: i32| {
                let value = f64::from((color >> shift) & 255) / 255.0;
                if value <= 0.04045 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * component(0) + 0.7152 * component(8) + 0.0722 * component(16) + 0.05
        };
        let (a, b) = (luminance(a), luminance(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn contrast_in_both_themes() {
        for scheme in [Scheme::Dark, Scheme::Light] {
            for accent in Appearance::ACCENTS {
                let c = Palette::new(Appearance { scheme, accent });
                let readable = |fg, bg| {
                    let ratio = contrast(fg, bg);
                    assert!(
                        ratio >= 4.5,
                        "{scheme:?} {accent:?} {fg:06x} on {bg:06x} = {ratio:.2}"
                    );
                };
                for bg in [
                    c.card,
                    c.base,
                    c.rail,
                    c.button,
                    c.hover,
                    c.pressed,
                    c.tint,
                    blend(c.tint, c.accent, 9),
                ] {
                    readable(c.accent, bg);
                    readable(c.ink, bg);
                }
                for bg in [c.card, c.rail, c.pressed, c.base] {
                    readable(c.muted, bg);
                }
                readable(c.warning, c.base);
                for (hover, down) in [(false, false), (true, false), (true, true)] {
                    readable(c.on_accent, c.primary(hover, down));
                }
                assert!(contrast(c.solid, c.card) >= 3.);
                assert!(contrast(c.off, c.card) >= 3.);
            }
        }
    }

    #[test]
    fn slide_anim_eases_and_settles_at_target() {
        let start = std::time::Instant::now();
        let anim = SlideAnim {
            from: 1.0,
            to: 4.0,
            start,
            settled: false,
        };
        assert_eq!(anim.value(start), (1.0, true));
        let (mid, running) = anim.value(start + std::time::Duration::from_millis(100));
        assert!(running);
        assert!(mid > 2.5 && mid < 4.0);
        assert_eq!(
            anim.value(start + std::time::Duration::from_millis(250)),
            (4.0, false)
        );
        let done = SlideAnim::done(4.0);
        assert_eq!(done.value(start), (4.0, false));
    }
}
