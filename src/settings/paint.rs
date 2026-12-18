use super::*;
use theme::rgb;
use windows_sys::Win32::{
    System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW},
    UI::Controls::{DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED, ODT_BUTTON},
};

#[derive(Clone, Copy)]
struct Palette {
    light: bool,
    base: u32,
    rail: u32,
    card: u32,
    line: u32,
    field: u32,
    border: u32,
    button: u32,
    hover: u32,
    pressed: u32,
    ink: u32,
    muted: u32,
    warning: u32,
    accent: u32,
    tint: u32,
    on_accent: u32,
    off: u32,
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
fn blend(a: u32, b: u32, b_percent: u32) -> u32 {
    let channel = |shift: u32| {
        let x = (a >> shift) & 255;
        let y = (b >> shift) & 255;
        ((x * (100 - b_percent) + y * b_percent + 50) / 100) << shift
    };
    channel(0) | channel(8) | channel(16)
}
impl Palette {
    fn swatch(light: bool, accent: Accent) -> u32 {
        let colors = if light {
            [0x6E4BCC, 0x2564C7, 0x137664, 0xB33364]
        } else {
            [0xAE97FF, 0x86B9FF, 0x76D7BF, 0xF495B4]
        };
        rgb(colors[accent as usize])
    }
    fn new(look: Appearance) -> Self {
        let light = match look.scheme {
            Scheme::Dark => false,
            Scheme::Light => true,
            Scheme::System => system_is_light(),
        };
        let tone = |dark, bright| rgb(if light { bright } else { dark });
        let accent = Self::swatch(light, look.accent);
        let base = tone(0x171420, 0xF6F5FA);
        Self {
            light,
            base,
            accent,
            rail: tone(0x13111B, 0xEFEEF5),
            card: tone(0x211E2D, 0xFFFFFF),
            line: tone(0x363143, 0xE3E0EB),
            field: tone(0x191622, 0xF8F7FB),
            border: tone(0x484257, 0xD5D0E1),
            button: tone(0x312D41, 0xEFEDF6),
            hover: tone(0x3D374F, 0xE6E3F1),
            pressed: tone(0x48405B, 0xDAD6E9),
            ink: tone(0xF7F5FF, 0x211D2F),
            muted: tone(0xB6B0C7, 0x615B73),
            warning: tone(0xFFC37B, 0xA75011),
            tint: blend(base, accent, 15),
            on_accent: tone(0x171420, 0xFFFFFF),
            off: tone(0x5A556C, 0x858095),
        }
    }
}

struct Font(HFONT);
impl Drop for Font {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.0);
        }
    }
}
struct Fonts {
    dpi: i32,
    heading: Font,
    brand: Font,
    regular: Font,
    medium: Font,
    small: Font,
    icon: Font,
}
impl Fonts {
    unsafe fn new(dpi: i32) -> Result<Self, String> {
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

pub(super) struct Skin {
    pub page: Cell<Page>,
    pub look: Cell<Appearance>,
    pub conflict: Cell<bool>,
    colors: Cell<Palette>,
    fonts: RefCell<Fonts>,
    rtl: bool,
}
impl Skin {
    pub unsafe fn attach(panel: &Panel, look: Appearance) -> Result<Box<Self>, String> {
        let colors = Palette::new(look);
        let skin = Box::new(Self {
            page: Cell::new(Page::General),
            look: Cell::new(look),
            conflict: Cell::new(false),
            colors: Cell::new(colors),
            fonts: RefCell::new(Fonts::new(panel.scale)?),
            rtl: i18n::rtl(),
        });
        if SetWindowSubclass(
            panel.hwnd,
            Some(subclass),
            1,
            std::ptr::from_ref(&*skin) as usize,
        ) == 0
        {
            return Err(last());
        }
        if colors.light {
            theme::titlebar_mode(panel.hwnd, false);
        }
        Ok(skin)
    }
    pub unsafe fn detach(&self, hwnd: HWND) {
        RemoveWindowSubclass(hwnd, Some(subclass), 1);
    }
    pub unsafe fn change(&self, hwnd: HWND, look: Appearance) {
        self.look.set(look);
        let colors = Palette::new(look);
        if self.colors.replace(colors).light != colors.light {
            theme::titlebar_mode(hwnd, !colors.light);
        }
    }
    pub unsafe fn rescale(&self, dpi: i32) -> Result<(), String> {
        if self.fonts.borrow().dpi != dpi {
            self.fonts.replace(Fonts::new(dpi)?);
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
        };
        if let Some(i) = item {
            canvas.button(i, self);
        } else {
            canvas.body(hwnd, self.page.get());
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
    match msg {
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
            let c = skin.colors.get();
            let (bg, ink) = match GetDlgCtrlID(l as _) {
                43 => (c.card, c.muted),
                56 => (c.base, c.warning),
                _ => (c.field, c.ink),
            };
            SetBkColor(dc, bg);
            SetTextColor(dc, ink);
            SetDCBrushColor(dc, bg);
            GetStockObject(DC_BRUSH) as _
        }
        WM_SETTINGCHANGE if skin.look.get().scheme == Scheme::System => {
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

struct Canvas<'a> {
    dc: HDC,
    rect: RECT,
    rtl: bool,
    colors: Palette,
    fonts: &'a Fonts,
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
    unsafe fn round(&self, rect: RECT, radius: i32, fill: u32, edge: u32) {
        SetDCBrushColor(self.dc, fill);
        SetDCPenColor(self.dc, edge);
        let d = self.px(radius * 2);
        RoundRect(self.dc, rect.left, rect.top, rect.right, rect.bottom, d, d);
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
    unsafe fn track(&self, y: i32, w: i32, h: i32) {
        let c = self.colors;
        self.round(
            self.bounds([EDGE - w - 8, y - 4, w + 8, h + 8]),
            (h + 8) / 2,
            c.field,
            c.line,
        );
    }
    unsafe fn body(&self, hwnd: HWND, page: Page) {
        let c = self.colors;
        let f = self.fonts;
        self.fill(self.rect, c.base);
        self.fill(self.bounds([0, 0, NAV_W, SETTINGS_H]), c.rail);
        self.fill(self.bounds([NAV_W - 1, 0, 1, SETTINGS_H]), c.line);
        self.logo(26, 24);
        self.text(
            concat!("v", env!("CARGO_PKG_VERSION")),
            self.bounds([30, 444, 140, 36]),
            &f.small,
            c.muted,
            DT_LEFT,
        );
        let heading = if page == Page::Capture {
            tr!(After)
        } else {
            page.title()
        };
        self.text(
            heading,
            self.bounds([CONTENT, 16, 320, 48]),
            &f.heading,
            c.ink,
            DT_LEFT,
        );
        let h = if page == Page::Appearance {
            180
        } else {
            CARD_H
        };
        self.round(
            self.bounds([CONTENT, CARD_TOP, END - CONTENT, h]),
            16,
            c.card,
            c.line,
        );
        match page {
            Page::General => {
                self.label(tr!(Language), [INSET, 100, 210, 40]);
                if i18n::LANGUAGES.len() <= 4 {
                    self.track(104, LANG_W * i18n::LANGUAGES.len() as i32, 32);
                }
                self.line(160);
                self.label(tr!(Folder), [INSET, 176, 260, 32]);
                self.line(272);
                self.label(tr!(Template), [INSET, 286, 220, 30]);
                for (i, y) in INPUT_Y.into_iter().enumerate() {
                    let active = GetFocus() == GetDlgItem(hwnd, 11 + i as i32);
                    self.round(
                        self.bounds([INSET, y, EDGE - INSET, 37]),
                        8,
                        c.field,
                        if active { c.accent } else { c.border },
                    );
                }
                self.text(
                    tr!(FilenameExample),
                    self.bounds([INSET, 376, 74, 26]),
                    &f.small,
                    c.muted,
                    DT_LEFT,
                );
            }
            Page::Capture => {
                for i in 1..4 {
                    self.line(CARD_TOP + i * SWITCH_ROW);
                }
            }
            Page::Shortcuts => {
                for (i, name) in [
                    tr!(Region),
                    tr!(Desktop),
                    tr!(WindowShortcut),
                    tr!(Avi),
                    tr!(Gif),
                ]
                .into_iter()
                .enumerate()
                {
                    let y = CARD_TOP + i as i32 * ROW;
                    if i > 0 {
                        self.line(y);
                    }
                    self.label(name, [INSET, y, 260, ROW]);
                }
            }
            Page::Appearance => {
                self.label(tr!(Theme), [INSET, 105, 186, 40]);
                self.track(108, MODE_W * 3, 34);
                self.line(170);
                self.label(tr!(Accent), [INSET, 195, 228, 40]);
            }
            Page::About => {
                self.logo(INSET, 110);
                for (i, (key, value)) in [
                    (tr!(Version), env!("CARGO_PKG_VERSION")),
                    (tr!(Developer), "uqruu8"),
                    (tr!(License), env!("CARGO_PKG_LICENSE")),
                    (tr!(Privacy), tr!(LocalOnly)),
                ]
                .into_iter()
                .enumerate()
                {
                    let y = 172 + i as i32 * 62;
                    self.line(y);
                    self.label(key, [INSET, y, 170, 62]);
                    self.text(
                        value,
                        self.bounds([EDGE - 282, y, 282, 62]),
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
        let focus = item.itemState & ODS_FOCUS != 0;
        let down = item.itemState & ODS_SELECTED != 0;
        let hover = GetWindowLongPtrW(item.hwndItem, GWLP_USERDATA) & 2 != 0;
        let selected = theme::selected(item.hwndItem);
        let w = (self.rect.right * 96 + f.dpi / 2) / f.dpi;
        let h = (self.rect.bottom * 96 + f.dpi / 2) / f.dpi;
        let mut buf = [0u16; 128];
        let n = GetWindowTextW(item.hwndItem, buf.as_mut_ptr(), buf.len() as _);
        let label = String::from_utf16_lossy(&buf[..n as usize]);
        let bg = match id {
            60..=64 => c.rail,
            APPLY | CANCEL | RESET | RESET_LOOK => c.base,
            _ => c.card,
        };
        self.fill(self.rect, bg);
        if matches!(id, 70..=72 | 80..=83) {
            let (first, count, width) = if id >= LANG {
                (LANG, i18n::LANGUAGES.len(), LANG_W)
            } else {
                (MODE, Appearance::SCHEMES.len(), MODE_W)
            };
            let x = -SEGMENT_PAD - (id - first) as i32 * width;
            self.round(
                self.bounds([x, -4, width * count as i32 + 8, h + 8]),
                (h + 8) / 2,
                c.field,
                c.line,
            );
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
            60..=64 => {
                let i = id - NAV;
                let active = skin.page.get().tab() == id;
                let fill = if active && !down {
                    if hover {
                        blend(c.tint, c.accent, 9)
                    } else {
                        c.tint
                    }
                } else {
                    state(bg)
                };
                self.round(self.rect, 10, fill, border(fill));
                let ink = if active {
                    c.accent
                } else if hover || focus {
                    c.ink
                } else {
                    c.muted
                };
                let icon = ["\u{e713}", "\u{e722}", "\u{e765}", "\u{e790}", "\u{e946}"][i];
                self.text(icon, self.bounds([12, 0, 26, h]), &f.icon, ink, DT_CENTER);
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
            20..=23 => {
                let fill = if down {
                    blend(bg, c.accent, 13)
                } else if hover {
                    blend(bg, c.accent, 7)
                } else {
                    bg
                };
                self.round(self.rect, 10, fill, border(fill));
                let hint = match id {
                    20 => tr!(ReviewHint),
                    23 => tr!(PreviewHint),
                    _ => "",
                };
                if hint.is_empty() {
                    self.label(&label, [12, 0, w - 90, h]);
                } else {
                    self.label(&label, [12, h / 2 - 24, w - 90, 24]);
                    self.text(
                        hint,
                        self.bounds([12, h / 2 + 2, w - 90, 22]),
                        &f.small,
                        c.muted,
                        DT_LEFT,
                    );
                }
                let track = if selected { c.accent } else { c.off };
                let track = if hover {
                    blend(track, c.ink, 12)
                } else {
                    track
                };
                let x = w - 56;
                let y = (h - 24) / 2;
                self.round(self.bounds([x, y, 44, 24]), 12, track, track);
                let size = if down { 20 } else { 18 };
                let x = x + if selected { 32 } else { 12 };
                let thumb = if selected { c.on_accent } else { rgb(0xFFFFFF) };
                self.round(
                    self.bounds([x - size / 2, y + 12 - size / 2, size, size]),
                    size / 2,
                    thumb,
                    thumb,
                );
            }
            70..=72 | 80..=83 => {
                let active = if id >= LANG {
                    selected
                } else {
                    skin.look.get().scheme as usize == id - MODE
                };
                let fill = if active {
                    blend(
                        c.accent,
                        c.on_accent,
                        if down {
                            20
                        } else if hover {
                            8
                        } else {
                            0
                        },
                    )
                } else {
                    state(bg)
                };
                self.round(
                    self.rect,
                    h / 2,
                    fill,
                    if focus && active { c.ink } else { border(fill) },
                );
                self.text(
                    &label,
                    self.rect,
                    &f.medium,
                    if active {
                        c.on_accent
                    } else if hover {
                        c.ink
                    } else {
                        c.muted
                    },
                    DT_CENTER,
                );
            }
            74..=77 => {
                let value = Appearance::ACCENTS[id - COLOR];
                let active = skin.look.get().accent == value;
                let color = Palette::swatch(c.light, value);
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
                        if focus { c.ink } else { color },
                        if focus { c.ink } else { color },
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
                    c.border
                };
                self.round(self.rect, h / 2, fill, edge);
                if unavailable {
                    let badge = self.bounds([10, h / 2 - 9, 18, 18]);
                    self.round(badge, 9, c.warning, c.warning);
                    self.text("!", badge, &f.medium, c.on_accent, DT_CENTER);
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
                    if down {
                        blend(c.accent, c.on_accent, 16)
                    } else if hover {
                        blend(c.accent, c.ink, 14)
                    } else {
                        c.accent
                    }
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
                    if chip { 15 } else { 9 },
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
