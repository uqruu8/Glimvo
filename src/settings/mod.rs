use super::*;
use std::cell::{Cell, RefCell};
use ui::{APPLY, BROWSE, CANCEL, CHIPS, FIRST, OPEN, Panel, RESET, SETTINGS_H, SETTINGS_W};

use windows_sys::Win32::System::SystemServices::{SS_CENTERIMAGE, SS_ENDELLIPSIS, SS_NOPREFIX};

mod paint;
mod pane;
mod preferences;
mod rounded;

pub const NAV: usize = 60;
pub const MODE: usize = 70;
pub const COLOR: usize = 74;
pub const RESET_LOOK: usize = 73;
pub const LANG: usize = 80;
const CONTENT: i32 = 222;
const END: i32 = SETTINGS_W - 28;
const INSET: i32 = CONTENT + 24;
const EDGE: i32 = END - 24;
const CARD_TOP: i32 = 80;
const CARD_H: i32 = 340;
const ROW: i32 = CARD_H / 5;
const SWITCH_ROW: i32 = CARD_H / 7;
const OPTION_W: i32 = 104;
const CODEC_Y: i32 = CARD_TOP + 5 * SWITCH_ROW + (SWITCH_ROW - 32) / 2;
const FPS_Y: i32 = CODEC_Y + SWITCH_ROW;
const NAV_W: i32 = 194;
const INPUT_Y: [i32; 2] = [220, 328];
const LANG_W: i32 = 62;
const MODE_W: i32 = 96;
const SEGMENT_PAD: i32 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    General,
    Capture,
    Shortcuts,
    Appearance,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Self; 6] = [
        Self::General,
        Self::Capture,
        Self::Shortcuts,
        Self::Appearance,
        Self::Privacy,
        Self::About,
    ];
    pub fn tab(self) -> usize {
        NAV + self as usize
    }
    fn title(self) -> &'static str {
        match self {
            Self::General => tr!(General),
            Self::Capture => tr!(Capture),
            Self::Shortcuts => tr!(Keys),
            Self::Appearance => tr!(Appearance),
            Self::Privacy => tr!(Privacy),
            Self::About => tr!(AboutTab),
        }
    }
    fn shows(self, id: usize) -> bool {
        match id {
            60..=65 | APPLY | CANCEL => true,
            11 | 12 | 31..=33 | 40..=43 | 80..=83 => self == Self::General,
            20..=23 | 25 | 28..=29 => self == Self::Capture,
            24 => self == Self::Privacy,
            26..=27 => self == Self::Capture && record::hevc_available(),
            50..=56 => self == Self::Shortcuts,
            70..=79 => self == Self::Appearance,
            _ => false,
        }
    }
}

pub struct Settings {
    panel: Panel,
    skin: Box<paint::Skin>,
    pub keys: RefCell<Vec<String>>,
    pub listening: Cell<Option<usize>>,
    language: usize,
}
impl std::ops::Deref for Settings {
    type Target = Panel;
    fn deref(&self) -> &Panel {
        &self.panel
    }
}
impl Drop for Settings {
    fn drop(&mut self) {
        unsafe { self.skin.detach(self.hwnd) }
    }
}

impl Settings {
    pub unsafe fn new(c: &Config) -> Result<Self, String> {
        let panel = Panel::new(tr!(Settings), SETTINGS_W, SETTINGS_H, false)?;
        let skin = paint::Skin::attach(&panel, c.appearance)?;
        let p = Self {
            panel,
            skin,
            keys: RefCell::default(),
            listening: Cell::default(),
            language: i18n::index(&c.language),
        };
        for (i, tab) in Page::ALL.into_iter().enumerate() {
            p.button(
                tab.title(),
                tab.tab(),
                [14, CARD_TOP + i as i32 * 42, NAV_W - 28, 40],
            )?;
        }
        p.button(tr!(ResetKeys), RESET, [END - 172, 24, 172, 34])?;
        p.control(
            "STATIC",
            "",
            56,
            SS_CENTERIMAGE as _,
            [359, 24, END - 541, 34],
        )?;
        p.button(tr!(RestoreLook), RESET_LOOK, [END - 166, 24, 166, 34])?;
        p.host.set(p.skin.pane.body);
        p.general(c)?;
        for (i, (id, title, on)) in [
            (20, tr!(EditFirst), c.edit),
            (21, tr!(CopyImage), c.copy),
            (22, tr!(Save), c.save),
            (23, tr!(ShowPreview), c.toast),
            (25, tr!(RecordCursor), c.cursor),
        ]
        .into_iter()
        .enumerate()
        {
            p.button(
                title,
                id,
                [
                    CONTENT + 12,
                    CARD_TOP + i as i32 * SWITCH_ROW + 3,
                    END - CONTENT - 24,
                    SWITCH_ROW - 6,
                ],
            )?;
            theme::mark(p.item(id), on);
        }
        p.button(
            tr!(History),
            24,
            [CONTENT + 12, CARD_TOP + 4, END - CONTENT - 24, 48],
        )?;
        theme::mark(p.item(24), c.history);
        for (id, y, labels, second) in [
            (26, CODEC_Y, ["H.264", "HEVC"], c.hevc),
            (28, FPS_Y, [tr!(Fps30), tr!(Fps60)], c.fps == 60),
        ] {
            for (i, label) in labels.into_iter().enumerate() {
                p.button(
                    label,
                    id + i,
                    [
                        EDGE - SEGMENT_PAD - (2 - i as i32) * OPTION_W,
                        y,
                        OPTION_W,
                        32,
                    ],
                )?;
                theme::mark(p.item(id + i), second == (i == 1));
            }
        }
        for i in 0..5 {
            p.button(
                "",
                FIRST + i,
                [EDGE - 194, CARD_TOP + i as i32 * ROW + 16, 194, 36],
            )?;
        }
        p.set_keys(&c.keys, 0);
        for (i, label) in [tr!(Dark), tr!(Light), tr!(System)].into_iter().enumerate() {
            p.button(
                label,
                MODE + i,
                [
                    EDGE - SEGMENT_PAD - (3 - i as i32) * MODE_W,
                    108,
                    MODE_W,
                    34,
                ],
            )?;
        }
        let accents = [
            tr!(Violet),
            tr!(Blue),
            tr!(Mint),
            tr!(Amber),
            tr!(Rose),
            tr!(Crimson),
        ];
        for (i, label) in accents.into_iter().enumerate() {
            p.button(
                label,
                COLOR + i,
                [EDGE - 4 - (accents.len() - i) as i32 * 46, 194, 46, 42],
            )?;
        }
        p.host.set(p.hwnd);
        p.button(tr!(Cancel), CANCEL, [END - 224, 444, 104, 36])?;
        p.button(tr!(Apply), APPLY, [END - 110, 444, 110, 36])?;
        p.switch(Page::General);
        Ok(p)
    }
    unsafe fn general(&self, c: &Config) -> Result<(), String> {
        let count = i18n::LANGUAGES.len();
        if count <= 4 {
            for (i, lang) in i18n::LANGUAGES.iter().enumerate() {
                let label = match lang.code {
                    "en" => tr!(EnglishShort),
                    "ar" => tr!(ArabicShort),
                    _ => lang.name,
                };
                self.button(
                    label,
                    LANG + i,
                    [
                        EDGE - SEGMENT_PAD - (count - i) as i32 * LANG_W,
                        104,
                        LANG_W,
                        32,
                    ],
                )?;
                theme::mark(self.item(LANG + i), self.language == i);
            }
        } else {
            let list = self.control(
                "COMBOBOX",
                "",
                31,
                CBS_DROPDOWNLIST as u32 | WS_VSCROLL,
                [EDGE - 200, 106, 200, 175],
            )?;
            for lang in i18n::LANGUAGES {
                SendMessageW(list, CB_ADDSTRING, 0, wide(lang.name).as_ptr() as _);
            }
            SendMessageW(list, CB_SETCURSEL, self.language, 0);
        }
        self.button(tr!(Browse), BROWSE, [EDGE - 178, 176, 102, 32])?;
        self.button(tr!(OpenDir), OPEN, [EDGE - 68, 176, 68, 32])?;
        let field = |id: usize, value: &str| {
            self.control(
                "EDIT",
                value,
                id,
                ES_AUTOHSCROLL as _,
                [INSET + 12, INPUT_Y[id - 11] + 8, EDGE - INSET - 24, 21],
            )
        };
        field(11, &c.dir.to_string_lossy())?;
        let pattern = field(12, &c.pattern)?;
        SendMessageW(
            pattern,
            windows_sys::Win32::UI::Controls::EM_SETSEL,
            c.pattern.encode_utf16().count(),
            -1,
        );
        for (i, name) in CHIPS.iter().enumerate() {
            self.button(name, 40 + i, [EDGE - 226 + i as i32 * 78, 286, 70, 30])?;
        }
        self.control(
            "STATIC",
            "",
            43,
            (SS_ENDELLIPSIS | SS_CENTERIMAGE | SS_NOPREFIX) as _,
            [INSET + 78, 376, EDGE - INSET - 78, 26],
        )?;
        self.refresh_preview();
        Ok(())
    }
    pub fn page(&self) -> Page {
        self.skin.page.get()
    }
    pub unsafe fn switch(&self, page: Page) {
        let visible = IsWindowVisible(self.hwnd) != 0;
        if visible {
            SendMessageW(self.hwnd, WM_SETREDRAW, 0, 0);
        }
        self.skin.page.set(page);
        let bottom = self.show_controls(|id| page.shows(id));
        let height = match page {
            Page::Appearance => 180,
            Page::Privacy => 216,
            _ => CARD_H,
        };
        self.skin
            .pane
            .layout(self.scale, height.max(bottom - CARD_TOP + 5), true);
        if visible {
            SendMessageW(self.hwnd, WM_SETREDRAW, 1, 0);
        }
        self.redraw();
    }
    pub unsafe fn refresh_codecs(&self) {
        if self.page() == Page::Capture {
            self.show_controls(|id| Page::Capture.shows(id));
            self.redraw();
        }
    }
    unsafe fn redraw(&self) {
        RedrawWindow(
            self.hwnd,
            null_mut(),
            null_mut(),
            RDW_INVALIDATE | RDW_ALLCHILDREN,
        );
    }
    pub unsafe fn appearance(&self, id: usize) {
        let mut look = self.skin.look.get();
        match id {
            70..=72 => look.scheme = Appearance::SCHEMES[id - MODE],
            74..=79 => look.accent = Appearance::ACCENTS[id - COLOR],
            RESET_LOOK => look = Appearance::default(),
            _ => return,
        }
        self.skin.change(self.hwnd, look);
        self.redraw();
    }
    pub unsafe fn monitor_changed(&mut self) -> Result<(), String> {
        self.panel.monitor_changed()?;
        self.skin.rescale(self.scale)?;
        self.skin.pane.resize(self.scale);
        self.redraw();
        Ok(())
    }
    #[cfg(test)]
    pub unsafe fn rescale(&mut self, dpi: i32) -> Result<(), String> {
        self.panel.rescale(dpi)?;
        self.skin.rescale(dpi)?;
        self.skin.pane.resize(dpi);
        Ok(())
    }
    pub unsafe fn navigate(&self, message: &MSG) -> bool {
        if !matches!(message.message, WM_KEYDOWN | WM_MOUSEWHEEL)
            || (message.hwnd != self.hwnd && IsChild(self.hwnd, message.hwnd) == 0)
        {
            return false;
        }
        let id = GetDlgCtrlID(message.hwnd) as usize;
        if message.message == WM_MOUSEWHEEL {
            return id != 31
                && self
                    .skin
                    .pane
                    .event(WM_MOUSEWHEEL, message.wParam, message.lParam);
        }
        let key = message.wParam;
        if matches!(key, 33 | 34) && id != 31 {
            return self.skin.pane.page(key == 34);
        }
        let ctrl_tab = key == 9 && GetKeyState(VK_CONTROL as _) < 0;
        if message.hwnd == self.hwnd && key == 9 && !ctrl_tab {
            SetFocus(GetDlgItem(self.hwnd, self.page().tab() as _));
            return true;
        }
        if key == 13 && id != 31 {
            let command = if matches!(id, 11 | 12) || message.hwnd == self.hwnd {
                APPLY
            } else {
                id
            };
            PostMessageW(self.hwnd, WM_COMMAND, command, 0);
            return true;
        }
        let (start, count, index) = if ctrl_tab {
            (NAV, Page::ALL.len(), self.page().tab())
        } else {
            match (id, key) {
                (60..=65, 38 | 40) => (NAV, Page::ALL.len(), id),
                (26..=29, 37 | 39) => (id & !1, 2, id),
                (70..=72, 37 | 39) => (MODE, Appearance::SCHEMES.len(), id),
                (74..=79, 37 | 39) => (COLOR, Appearance::ACCENTS.len(), id),
                (80..=83, 37 | 39) => (LANG, i18n::LANGUAGES.len(), id),
                _ => return false,
            }
        };
        let back = if ctrl_tab {
            GetKeyState(VK_SHIFT as _) < 0
        } else if start == NAV {
            key == 38
        } else {
            (key == 37) != i18n::rtl()
        };
        let target = start + (index - start + if back { count - 1 } else { 1 }) % count;
        SetFocus(self.item(target));
        self.reveal_focus();
        PostMessageW(self.hwnd, WM_COMMAND, target, 0);
        true
    }
    pub unsafe fn reveal_focus(&self) {
        self.skin.pane.reveal(GetFocus());
    }
    pub unsafe fn refresh_preview(&self) {
        let label = preview(&self.text(12), now()).unwrap_or_else(|_| tr!(Invalid).into());
        self.set(43, &label)
    }
    pub unsafe fn insert(&self, chip: &str) {
        let field = self.item(12);
        SetFocus(field);
        SendMessageW(
            field,
            windows_sys::Win32::UI::Controls::EM_REPLACESEL,
            1,
            wide(chip).as_ptr() as _,
        );
        self.refresh_preview();
    }
    pub unsafe fn set_keys(&self, keys: &str, busy: u8) {
        *self.keys.borrow_mut() = keys.split_whitespace().map(str::to_owned).collect();
        self.display_keys(busy);
    }
    pub unsafe fn display_keys(&self, busy: u8) {
        for (i, name) in self.keys.borrow().iter().enumerate() {
            let waiting = self.listening.get() == Some(i);
            if waiting {
                self.set(FIRST + i, tr!(Listen));
            } else if busy & (1 << i) != 0 {
                self.set(FIRST + i, &format!("!  {name}"));
            } else {
                self.set(FIRST + i, name);
            }
            theme::mark(self.item(FIRST + i), waiting);
        }
        self.skin.conflict.set(busy != 0);
        InvalidateRect(
            GetDlgItem(self.hwnd, Page::Shortcuts.tab() as _),
            null_mut(),
            0,
        );
        self.set(56, if busy != 0 { tr!(HotkeyBusy) } else { "" });
    }
    pub unsafe fn draft(&self) -> Config {
        let checked = |id| theme::selected(self.item(id));
        Config {
            language: i18n::LANGUAGES[self.language].code.into(),
            appearance: self.skin.look.get(),
            dir: self.text(11).trim().into(),
            pattern: self.text(12),
            keys: self.keys.borrow().join(" "),
            edit: checked(20),
            copy: checked(21),
            save: checked(22),
            toast: checked(23),
            history: checked(24),
            cursor: checked(25),
            hevc: checked(27),
            fps: if checked(29) { 60 } else { 30 },
        }
    }
    pub unsafe fn read(&self) -> Result<Config, String> {
        let c = self.draft();
        if let Err(e) = c.validate() {
            self.switch(if !c.copy && !c.save {
                Page::Capture
            } else {
                Page::General
            });
            return Err(e);
        }
        Ok(c)
    }
}
