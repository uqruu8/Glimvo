pub struct Language {
    pub code: &'static str,
    pub name: &'static str,
    pub rtl: bool,
    strings: &'static [&'static str],
}
include!(concat!(env!("OUT_DIR"), "/catalog.rs"));

#[cfg(not(test))]
static CURRENT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
#[cfg(test)]
thread_local! {static CURRENT:std::cell::Cell<usize>=const{std::cell::Cell::new(0)};}

pub fn index(code: &str) -> usize {
    LANGUAGES.iter().position(|l| l.code == code).unwrap_or(0)
}
pub fn select(code: &str) {
    #[cfg(not(test))]
    CURRENT.store(index(code), std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    CURRENT.set(index(code));
}
pub fn current() -> &'static Language {
    #[cfg(not(test))]
    let i = CURRENT.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(test)]
    let i = CURRENT.get();
    &LANGUAGES[i]
}
fn lookup(lang: &Language, key: Key) -> &'static str {
    let i = key as usize;
    lang.strings
        .get(i)
        .copied()
        .filter(|s| !s.is_empty())
        .unwrap_or(LANGUAGES[0].strings[i])
}
pub fn text(key: Key) -> &'static str {
    lookup(current(), key)
}
pub fn rtl() -> bool {
    current().rtl
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn english_arabic_parity() {
        let ar = &LANGUAGES[index("ar")];
        assert_eq!(ar.code, "ar");
        assert!(ar.rtl);
        assert_eq!(LANGUAGES[0].strings.len(), ar.strings.len());
        for (en, s) in LANGUAGES[0].strings.iter().zip(ar.strings) {
            assert!(!s.is_empty(), "Missing Arabic for {en}");
        }
    }
    #[test]
    fn fallback() {
        let partial = Language {
            code: "zz",
            name: "Test",
            rtl: false,
            strings: &[""; Key::Apply as usize + 1],
        };
        assert_eq!(lookup(&partial, Key::Apply), "Apply");
        assert_eq!(lookup(&partial, Key::Window), text(Key::Window));
        assert_eq!(index("unknown"), 0);
        select("ar");
        assert_eq!(text(Key::Apply), "تطبيق");
        select("en");
        assert_eq!(text(Key::Apply), "Apply");
    }
}
