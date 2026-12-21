use super::*;
use std::fmt;

pub const DEFAULTS: &str = "PrtScr Shift+PrtScr Ctrl+PrtScr Ctrl+Shift+R Ctrl+Shift+G";
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Binding {
    mods: u32,
    vk: u32,
}
const MODIFIERS: [(&str, u32); 4] = [
    ("Ctrl", MOD_CONTROL),
    ("Alt", MOD_ALT),
    ("Shift", MOD_SHIFT),
    ("Win", MOD_WIN),
];
impl Binding {
    fn valid(self) -> bool {
        match self.vk {
            0x30..=0x39 | 0x41..=0x5a => self.mods & (MOD_CONTROL | MOD_ALT | MOD_WIN) != 0,
            0x2c | 0x70..=0x87 => true,
            _ => false,
        }
    }
    fn parse(s: &str) -> Option<Self> {
        let mut parts = s.rsplit('+');
        let name = parts.next()?.to_ascii_uppercase();
        let vk = match name.as_str() {
            "PRTSCR" => 0x2c,
            _ if name.len() == 1 => name.as_bytes()[0] as u32,
            _ => {
                let n = name.strip_prefix('F')?.parse::<u32>().ok()?;
                if !(1..=24).contains(&n) {
                    return None;
                }
                0x6f + n
            }
        };
        let mut mods = 0;
        for part in parts {
            let flag = MODIFIERS
                .iter()
                .find(|(n, _)| n.eq_ignore_ascii_case(part))?
                .1;
            if mods & flag != 0 {
                return None;
            }
            mods |= flag
        }
        let key = Self { mods, vk };
        key.valid().then_some(key)
    }
    pub unsafe fn pressed(vk: u32) -> Option<Self> {
        let mut mods = 0;
        for (key, flag) in [
            (VK_CONTROL, MOD_CONTROL),
            (VK_SHIFT, MOD_SHIFT),
            (VK_MENU, MOD_ALT),
            (VK_LWIN, MOD_WIN),
            (VK_RWIN, MOD_WIN),
        ] {
            if GetKeyState(key as i32) < 0 {
                mods |= flag
            }
        }
        let key = Self { mods, vk };
        key.valid().then_some(key)
    }
}
impl fmt::Display for Binding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (name, flag) in MODIFIERS {
            if self.mods & flag != 0 {
                write!(f, "{name}+")?
            }
        }
        match self.vk {
            0x2c => f.write_str("PrtScr"),
            0x70..=0x87 => write!(f, "F{}", self.vk - 0x6f),
            k => write!(f, "{}", k as u8 as char),
        }
    }
}
fn migrate(raw: &str) -> String {
    if raw == "1 2 3 4 5" {
        return DEFAULTS.into();
    }
    if raw
        .split_whitespace()
        .all(|s| s.len() == 1 && s.as_bytes()[0].is_ascii_alphanumeric())
    {
        return raw
            .split_whitespace()
            .map(|s| format!("Ctrl+Shift+{}", s.to_ascii_uppercase()))
            .collect::<Vec<_>>()
            .join(" ");
    }
    raw.into()
}
pub fn restore(raw: &str) -> Option<String> {
    let text = migrate(raw);
    if parse(&text).is_ok() {
        return Some(text);
    }
    let mut keys = parse(DEFAULTS).ok()?;
    let mut found = false;
    for (i, word) in text.split_whitespace().take(5).enumerate() {
        if let Some(key) = Binding::parse(word)
            && (keys[i] == key || !keys.contains(&key))
        {
            keys[i] = key;
            found = true;
        }
    }
    found.then(|| keys.map(|key| key.to_string()).join(" "))
}

pub fn parse(raw: &str) -> Result<[Binding; 5], String> {
    let mut keys = Vec::with_capacity(5);
    for word in raw.split_whitespace() {
        let key = Binding::parse(word).ok_or(tr!(FiveKeys))?;
        if keys.contains(&key) {
            return Err(tr!(UniqueKeys).into());
        }
        keys.push(key)
    }
    keys.try_into().map_err(|_| tr!(FiveKeys).into())
}
pub unsafe fn clear(hwnd: HWND) {
    for id in 1..=5 {
        UnregisterHotKey(hwnd, id);
    }
}
pub unsafe fn register(hwnd: HWND, c: &Config) -> Result<u8, String> {
    let keys = c.bindings()?;
    clear(hwnd);
    let mut busy = 0;
    for (i, key) in keys.iter().enumerate() {
        if RegisterHotKey(hwnd, i as i32 + 1, key.mods | MOD_NOREPEAT, key.vk) == 0 {
            busy |= 1 << i
        }
    }
    Ok(busy)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let keys = parse(DEFAULTS).unwrap();
        assert_eq!(keys.map(|k| k.to_string()).join(" "), DEFAULTS);
        assert_eq!(
            Binding::parse("alt+ctrl+f9").unwrap().to_string(),
            "Ctrl+Alt+F9"
        );
        assert_eq!(Binding::parse("win+1").unwrap().to_string(), "Win+1");
    }
    #[test]
    fn reject_invalid() {
        for bad in [
            "Q",
            "Shift+A",
            "Ctrl+Ctrl+R",
            "Ctrl+",
            "F25",
            "Alt+F0",
            "Ctrl+?",
        ] {
            assert!(Binding::parse(bad).is_none())
        }
        assert!(parse("F1 F2 F3 F4 f1").is_err())
    }
    #[test]
    fn legacy() {
        assert_eq!(migrate("1 2 3 4 5"), DEFAULTS);
        assert_eq!(
            parse(&migrate("X B C V G")).unwrap()[0].to_string(),
            "Ctrl+Shift+X"
        )
    }
}
