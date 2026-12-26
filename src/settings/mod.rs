use super::*;
use std::cell::{Cell, RefCell};
use ui::{APPLY, BROWSE, CANCEL, CHIPS, CLOSE, FIRST, OPEN, Panel, RESET, SETTINGS_H, SETTINGS_W};

use windows_sys::Win32::System::SystemServices::{SS_CENTERIMAGE, SS_ENDELLIPSIS, SS_NOPREFIX};

pub(crate) mod paint;
mod pane;
mod preferences;
pub(crate) mod rounded;
pub(crate) mod shadow;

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
const ROW: i32 = 66;
const SWITCH_ROW: i32 = 48;
const OPTION_W: i32 = 104;
const CODEC_Y: i32 = CARD_TOP + 5 * SWITCH_ROW + 7;
const FPS_Y: i32 = CODEC_Y + 52;
const NAV_W: i32 = 194;
const INPUT_Y: [i32; 2] = [196, 302];
const LANG_W: i32 = 88;
const MODE_W: i32 = 92;
const SEGMENT_GAP: i32 = 8;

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
            60..=65 | APPLY | CANCEL | CLOSE => true,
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
                [14, CARD_TOP + i as i32 * 44, NAV_W - 28, 38],
            )?;
        }
        p.button("", CLOSE, [END - 32, 22, 32, 32])?;
        p.button(tr!(ResetKeys), RESET, [END - 216, 22, 172, 32])?;
        p.control(
            "STATIC",
            "",
            56,
            SS_CENTERIMAGE as _,
            [359, 22, END - 585, 32],
        )?;
        p.button(tr!(RestoreLook), RESET_LOOK, [END - 210, 22, 166, 32])?;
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
                [CONTENT, CARD_TOP + i as i32 * SWITCH_ROW, END - CONTENT, 42],
            )?;
            theme::mark(p.item(id), on);
        }
        p.button(tr!(History), 24, [CONTENT, CARD_TOP, END - CONTENT, 52])?;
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
                        EDGE - (2 - i as i32) * OPTION_W - (1 - i as i32) * SEGMENT_GAP,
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
                [EDGE - 194, CARD_TOP + i as i32 * ROW + 11, 194, 36],
            )?;
        }
        p.set_keys(&c.keys, 0);
        for (i, label) in [tr!(Dark), tr!(Light), tr!(System)].into_iter().enumerate() {
            p.button(
                label,
                MODE + i,
                [
                    EDGE - (3 - i as i32) * MODE_W - (2 - i as i32) * SEGMENT_GAP,
                    95,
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
                [EDGE - 4 - (accents.len() - i) as i32 * 46, 167, 46, 42],
            )?;
        }
        p.host.set(p.hwnd);
        p.button(tr!(Cancel), CANCEL, [END - 226, 444, 104, 36])?;
        p.button(tr!(Apply), APPLY, [END - 110, 444, 110, 36])?;
        p.switch(Page::General);
        Ok(p)
    }
    unsafe fn general(&self, c: &Config) -> Result<(), String> {
        let count = i18n::LANGUAGES.len();
        if count <= 4 {
            for (i, lang) in i18n::LANGUAGES.iter().enumerate() {
                self.button(
                    lang.name,
                    LANG + i,
                    [
                        EDGE - (count - i) as i32 * LANG_W - (count - 1 - i) as i32 * SEGMENT_GAP,
                        92,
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
                [EDGE - 200, 94, 200, 175],
            )?;
            for lang in i18n::LANGUAGES {
                SendMessageW(list, CB_ADDSTRING, 0, wide(lang.name).as_ptr() as _);
            }
            SendMessageW(list, CB_SETCURSEL, self.language, 0);
        }
        self.button(tr!(Browse), BROWSE, [EDGE - 180, 156, 102, 32])?;
        self.button(tr!(OpenDir), OPEN, [EDGE - 68, 156, 68, 32])?;
        let field = |id: usize, value: &str| {
            self.control(
                "EDIT",
                value,
                id,
                ES_AUTOHSCROLL as _,
                [INSET + 12, INPUT_Y[id - 11] + 7, EDGE - INSET - 24, 21],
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
            self.button(name, 40 + i, [EDGE - 226 + i as i32 * 78, 262, 70, 30])?;
        }
        self.control(
            "STATIC",
            "",
            43,
            (SS_ENDELLIPSIS | SS_CENTERIMAGE | SS_NOPREFIX) as _,
            [INSET + 78, 348, EDGE - INSET - 78, 26],
        )?;
        self.refresh_preview();
        Ok(())
    }
    pub fn page(&self) -> Page {
        self.skin.page.get()
    }
    pub unsafe fn switch(&self, page: Page) {
        let old = self.skin.page.get();
        let visible = IsWindowVisible(self.hwnd) != 0;
        if visible {
            SendMessageW(self.hwnd, WM_SETREDRAW, 0, 0);
        }
        self.skin.page.set(page);
        if visible && old != page {
            self.skin
                .slide_to(6, old as usize as f32, page as usize as f32);
        } else if !visible {
            self.skin.set_slide(6, page as usize as f32);
        }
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
    pub unsafe fn animate_language(&self, old_language: usize) {
        if !cfg!(test) && old_language != self.language && i18n::LANGUAGES.len() <= 4 {
            self.skin
                .slide_to(10, old_language as f32, self.language as f32);
        }
    }
    pub unsafe fn slide_option(&self, id: usize) {
        if IsWindowVisible(self.hwnd) == 0 {
            return;
        }
        let other = id ^ 1;
        if !theme::selected(self.item(id)) && theme::selected(self.item(other)) {
            let slot = if id < 28 { 7 } else { 8 };
            self.skin
                .slide_to(slot, (other & 1) as f32, (id & 1) as f32);
        }
    }
    pub unsafe fn refresh_codecs(&self) {
        if self.page() == Page::Capture {
            self.show_controls(|id| Page::Capture.shows(id));
            self.redraw();
        }
    }
    unsafe fn redraw(&self) {
        let flags = RDW_INVALIDATE
            | RDW_ALLCHILDREN
            | if IsWindowVisible(self.hwnd) != 0 {
                RDW_UPDATENOW
            } else {
                0
            };
        RedrawWindow(self.hwnd, null_mut(), null_mut(), flags);
    }
    pub unsafe fn appearance(&self, id: usize) {
        let mut look = self.skin.look.get();
        let old_scheme = look.scheme as usize;
        match id {
            70..=72 => look.scheme = Appearance::SCHEMES[id - MODE],
            74..=79 => look.accent = Appearance::ACCENTS[id - COLOR],
            RESET_LOOK => look = Appearance::default(),
            _ => return,
        }
        let new_scheme = look.scheme as usize;
        if old_scheme != new_scheme {
            if IsWindowVisible(self.hwnd) != 0 {
                self.skin.slide_to(9, old_scheme as f32, new_scheme as f32);
            } else {
                self.skin.set_slide(9, new_scheme as f32);
            }
        }
        ui::set_look(look);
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
        if key == 9 && !ctrl_tab {
            self.skin.focus_ring.set(true);
            if message.hwnd == self.hwnd {
                SetFocus(GetDlgItem(self.hwnd, self.page().tab() as _));
                return true;
            }
            return false;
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
        self.skin.focus_ring.set(true);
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
