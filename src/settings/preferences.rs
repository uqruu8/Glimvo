use super::*;

impl App {
    fn conflicts(&self, p: &Settings) -> u8 {
        let Ok(keys) = self.c.bindings() else {
            return 0;
        };
        p.keys
            .borrow()
            .iter()
            .enumerate()
            .fold(0, |bits, (i, name)| {
                if keys
                    .iter()
                    .enumerate()
                    .any(|(j, k)| self.busy & (1 << j) != 0 && k.to_string() == *name)
                {
                    bits | 1 << i
                } else {
                    bits
                }
            })
    }
    unsafe fn stop_listening(&mut self) -> Result<(), String> {
        if let Some(p) = &self.settings
            && p.listening.take().is_some()
        {
            self.busy = hotkey::register(self.hwnd, &self.c)?;
            p.display_keys(self.conflicts(p));
        }
        Ok(())
    }
    pub unsafe fn record_key(&mut self, m: &MSG) -> Result<bool, String> {
        let Some(p) = &self.settings else {
            return Ok(false);
        };
        let Some(index) = p.listening.get() else {
            return Ok(p.navigate(m));
        };
        if GetFocus() != p.item(ui::FIRST + index) {
            self.stop_listening()?;
            return Ok(false);
        }
        let key = m.wParam as u32;
        if !matches!(m.message, WM_KEYDOWN | WM_SYSKEYDOWN)
            && !(m.message == WM_KEYUP && key == VK_SNAPSHOT as u32)
        {
            return Ok(false);
        }
        if key == 27 {
            self.stop_listening()?;
            return Ok(true);
        }
        if matches!(key,16..=18|91|92|160..=165) {
            return Ok(true);
        }
        let Some(combo) = hotkey::Binding::pressed(key) else {
            p.set(56, tr!(FiveKeys));
            return Ok(true);
        };
        let name = combo.to_string();
        if p.keys
            .borrow()
            .iter()
            .enumerate()
            .any(|(i, s)| i != index && *s == name)
        {
            p.set(56, tr!(UniqueKeys));
            return Ok(true);
        }
        p.keys.borrow_mut()[index] = name;
        self.stop_listening()?;
        Ok(true)
    }
    unsafe fn language(&mut self, index: usize) -> Result<(), String> {
        let Some(lang) = i18n::LANGUAGES.get(index) else {
            return Ok(());
        };
        let Some(old) = &self.settings else {
            return Ok(());
        };
        if lang.code == self.c.language {
            return Ok(());
        }
        let old_language = i18n::index(&self.c.language);
        let mut draft = old.draft();
        draft.language = lang.code.into();
        let mut saved = self.c.clone();
        saved.language = draft.language.clone();
        i18n::select(&draft.language);
        let result = (|| {
            let mut p = Settings::new(&draft)?;
            p.follow(old);
            p.monitor_changed()?;
            p.switch(old.page());
            p.display_keys(self.conflicts(&p));
            ui::persist(&saved)?;
            Ok::<_, String>(p)
        })();
        let p = match result {
            Ok(p) => p,
            Err(e) => {
                i18n::select(&self.c.language);
                SendMessageW(old.item(31), CB_SETCURSEL, i18n::index(&self.c.language), 0);
                return Err(e);
            }
        };
        self.c = saved;
        self.settings = Some(p);
        if let Some(pin) = &self.pin {
            SetWindowTextW(pin.hwnd, wide(tr!(PinTitle)).as_ptr());
        }
        if let Some(ed) = &mut self.editor {
            ed.translate(!self.exporting)?
        }
        if let Some(p) = &self.settings {
            p.animate_language(old_language);
            p.show();
            let id = if i18n::LANGUAGES.len() <= 4 {
                settings::LANG + index
            } else {
                31
            };
            SetFocus(p.item(id));
        }
        Ok(())
    }
    pub unsafe fn preference_event(&mut self, msg: u32, l: isize) -> Result<(), String> {
        let id = l as usize & 0xffff;
        let notification = (l as usize >> 16) & 0xffff;
        if msg == WM_COMMAND && notification == 0
            || msg == WM_CLOSE
            || msg == WM_KEYDOWN && id == 27
        {
            self.stop_listening()?
        }
        let Some(p) = &self.settings else {
            return Ok(());
        };
        match (msg, id, notification) {
            (WM_CLOSE, _, _) | (WM_COMMAND, ui::CANCEL | ui::CLOSE, 0) | (WM_KEYDOWN, 27, _) => {
                self.settings = None
            }
            (WM_DPICHANGED, _, _) => {
                if let Some(p) = &mut self.settings {
                    p.monitor_changed()?
                }
            }
            (WM_COMMAND, 12, n) if n == EN_CHANGE as usize => p.refresh_preview(),
            (WM_COMMAND, 11 | 12, n) if n == EN_SETFOCUS as usize || n == EN_KILLFOCUS as usize => {
                InvalidateRect(p.hwnd, null_mut(), 0);
            }
            (WM_COMMAND, 31, n) if n == CBN_SELCHANGE as usize => {
                self.language(SendMessageW(p.item(31), CB_GETCURSEL, 0, 0) as usize)?
            }
            (WM_COMMAND, 80..=83, 0) => self.language(id - settings::LANG)?,
            (WM_COMMAND, 60..=65, 0) => {
                p.switch(Page::ALL[id - settings::NAV]);
                SetFocus(GetDlgItem(p.hwnd, id as _));
                if p.page() == Page::Capture && !record::probed() {
                    self.worker(|| {
                        record::probe();
                        Completion::Codecs
                    })?;
                }
            }
            (WM_COMMAND, 70..=79, 0) => p.appearance(id),
            (WM_COMMAND, ui::BROWSE, 0) => {
                if let Some(path) = folder::pick(p.hwnd, &p.text(11))? {
                    p.set(11, &path)
                }
            }
            (WM_COMMAND, ui::OPEN, 0) => folder::open(&p.draft().dir)?,
            (WM_COMMAND, 40..=42, 0) => p.insert(ui::CHIPS[id - 40]),
            (WM_COMMAND, 20..=25, 0) => {
                let checked = theme::selected(p.item(id));
                theme::mark(p.item(id), !checked);
            }
            (WM_COMMAND, 26..=29, 0) => {
                p.slide_option(id);
                theme::mark(p.item(id), true);
                theme::mark(p.item(id ^ 1), false);
            }
            (WM_COMMAND, 50..=54, 0) => {
                hotkey::clear(self.hwnd);
                SetFocus(p.item(id));
                p.listening.set(Some(id - ui::FIRST));
                p.display_keys(self.conflicts(p));
            }
            (WM_COMMAND, ui::RESET, 0) => {
                p.set_keys(hotkey::DEFAULTS, 0);
                p.display_keys(self.conflicts(p));
            }
            (WM_COMMAND, ui::APPLY, 0) => {
                let c = p.read()?;
                if let Err(e) = ui::apply(&c) {
                    p.switch(Page::General);
                    return Err(e);
                }
                ui::set_look(c.appearance);
                self.busy = hotkey::register(self.hwnd, &c)?;
                self.c = c;
                if self.busy == 0 {
                    self.settings = None
                } else {
                    p.switch(Page::Shortcuts);
                    p.display_keys(self.busy)
                }
            }
            _ => {}
        }
        Ok(())
    }
}
