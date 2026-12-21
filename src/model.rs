use std::{
    fs::{File, OpenOptions},
    io,
    path::{Path, PathBuf},
};
use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};

#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}
pub type Pt = (i32, i32);
impl Area {
    pub fn between(a: Pt, b: Pt) -> Self {
        Self {
            x: a.0.min(b.0),
            y: a.1.min(b.1),
            w: a.0.abs_diff(b.0).min(i32::MAX as u32) as i32,
            h: a.1.abs_diff(b.1).min(i32::MAX as u32) as i32,
        }
    }
    pub fn clip(self, r: Self) -> Option<Self> {
        let x = self.x.max(r.x);
        let y = self.y.max(r.y);
        let overlap = |a: i32, len: i32, b: i32, other: i32| {
            i32::try_from(
                (i64::from(a) + i64::from(len)).min(i64::from(b) + i64::from(other))
                    - i64::from(a.max(b)),
            )
            .ok()
        };
        let w = overlap(self.x, self.w, r.x, r.w)?;
        let h = overlap(self.y, self.h, r.y, r.h)?;
        (w > 0 && h > 0).then_some(Self { x, y, w, h })
    }
}
pub struct Shot {
    pub redacted: bool,
    pub w: i32,
    pub h: i32,
    pub data: Vec<u8>,
}
pub fn pixel_bytes(w: i32, h: i32) -> Option<usize> {
    if !(1..=32767).contains(&w) || !(1..=32767).contains(&h) {
        return None;
    }
    let pixels = (w as usize).checked_mul(h as usize)?;
    (pixels <= 64_000_000).then_some(pixels * 4)
}
pub fn pixel_buffer(w: i32, h: i32) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    data.try_reserve_exact(pixel_bytes(w, h).ok_or(tr!(TooLarge))?)
        .map_err(|_| tr!(Memory))?;
    Ok(data)
}
impl Shot {
    pub fn valid(&self) -> bool {
        pixel_bytes(self.w, self.h) == Some(self.data.len())
    }
    pub fn duplicate(&self) -> Result<Self, String> {
        if !self.valid() {
            return Err(tr!(Canvas).into());
        }
        let mut data = pixel_buffer(self.w, self.h)?;
        data.extend_from_slice(&self.data);
        Ok(Self {
            w: self.w,
            h: self.h,
            redacted: self.redacted,
            data,
        })
    }
    pub fn crop(&self, r: Area) -> Option<Self> {
        if !self.valid() {
            return None;
        }
        let r = r.clip(Area {
            w: self.w,
            h: self.h,
            ..Default::default()
        })?;
        let mut data = pixel_buffer(r.w, r.h).ok()?;
        for y in r.y..r.y + r.h {
            let i = ((y * self.w + r.x) * 4) as usize;
            data.extend_from_slice(&self.data[i..i + r.w as usize * 4]);
        }
        Some(Self {
            w: r.w,
            h: r.h,
            redacted: self.redacted,
            data,
        })
    }
    pub fn png(&self, file: impl std::io::Write) -> io::Result<()> {
        if !self.valid() {
            return Err(io::Error::other(tr!(Canvas)));
        }
        let mut out = std::io::BufWriter::new(file);
        let mut enc = png::Encoder::new(&mut out, self.w as _, self.h as _);
        enc.set_color(png::ColorType::Rgb);
        enc.set_compression(png::Compression::Fast);
        let mut writer = enc.write_header()?;
        let mut stream = writer.stream_writer_with_size(64 * 1024)?;
        let mut rgb = Vec::with_capacity(self.w as usize * 3);
        for row in self.data.chunks_exact(self.w as usize * 4) {
            rgb.clear();
            for p in row.as_chunks::<4>().0 {
                rgb.extend_from_slice(&[p[2], p[1], p[0]])
            }
            std::io::Write::write_all(&mut stream, &rgb)?;
        }
        stream.finish()?;
        writer.finish()?;
        std::io::Write::flush(&mut out)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scheme {
    #[default]
    Dark,
    Light,
    System,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Accent {
    #[default]
    Violet,
    Blue,
    Mint,
    Amber,
    Rose,
    Crimson,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Appearance {
    pub scheme: Scheme,
    pub accent: Accent,
}
impl Appearance {
    pub const SCHEMES: [Scheme; 3] = [Scheme::Dark, Scheme::Light, Scheme::System];
    pub const ACCENTS: [Accent; 6] = [
        Accent::Violet,
        Accent::Blue,
        Accent::Mint,
        Accent::Amber,
        Accent::Rose,
        Accent::Crimson,
    ];
    const MODES: [&'static str; 3] = ["dark", "light", "system"];
    const COLORS: [&'static str; Self::ACCENTS.len()] =
        ["violet", "blue", "mint", "amber", "rose", "crimson"];

    fn parse(line: &str) -> Option<Self> {
        if line.is_empty() {
            return Some(Self::default());
        }
        let value = line.strip_prefix("appearance=")?;
        let (mode, color) = value.split_once(',').unwrap_or((value, ""));
        Some(Self {
            scheme: Self::SCHEMES[Self::MODES
                .iter()
                .position(|s| *s == mode)
                .unwrap_or_default()],
            accent: Self::ACCENTS[Self::COLORS
                .iter()
                .position(|s| *s == color)
                .unwrap_or_default()],
        })
    }
    fn append(self, text: &mut String) {
        if self != Self::default() {
            text.push_str("appearance=");
            text.push_str(Self::MODES[self.scheme as usize]);
            text.push(',');
            text.push_str(Self::COLORS[self.accent as usize]);
            text.push('\n');
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub dir: PathBuf,
    pub pattern: String,
    pub copy: bool,
    pub history: bool,
    pub fps: u32,
    pub hevc: bool,
    pub cursor: bool,
    pub save: bool,
    pub toast: bool,
    pub edit: bool,
    pub keys: String,
    pub language: String,
    pub appearance: Appearance,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            dir: std::env::var_os("USERPROFILE")
                .map(PathBuf::from)
                .unwrap_or_default()
                .join("Pictures")
                .join("Glimvo"),
            pattern: "{date}_{time}_{kind}".into(),
            copy: true,
            history: true,
            fps: 30,
            hevc: false,
            cursor: true,
            save: true,
            toast: true,
            edit: false,
            keys: crate::hotkey::DEFAULTS.into(),
            language: "en".into(),
            appearance: Appearance::default(),
        }
    }
}
pub fn now() -> SYSTEMTIME {
    unsafe {
        let mut t = SYSTEMTIME::default();
        GetLocalTime(&mut t);
        t
    }
}
pub fn preview(pattern: &str, t: SYSTEMTIME) -> Result<String, String> {
    stem(pattern, "region", t).map(|s| format!("{s}.png"))
}
const MAX_SETTINGS: u64 = 16 * 1024;

fn settings_file(path: &Path) -> io::Result<File> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    use windows_sys::Win32::Storage::FileSystem::*;

    let file = OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    if info.dwFileAttributes & (FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT) != 0
        || info.nNumberOfLinks != 1
    {
        return Err(io::Error::other(tr!(InvalidSettings)));
    }
    Ok(file)
}

fn replace_settings(path: &Path, text: &str) -> io::Result<()> {
    use std::io::{Read, Seek, Write};
    use std::os::windows::{ffi::OsStrExt, fs::OpenOptionsExt};
    use windows_sys::Win32::Storage::FileSystem::*;

    let tmp = path.with_added_extension(format!("{}.{}.tmp", std::process::id(), unsafe {
        windows_sys::Win32::System::SystemInformation::GetTickCount64()
    }));
    let mut file = OpenOptions::new()
        .create_new(true)
        .read(true)
        .write(true)
        .share_mode(0)
        .open(&tmp)?;
    let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
    let from = wide(&tmp);
    let result = (|| {
        file.write_all(text.as_bytes())?;
        file.sync_all()?;
        file.rewind()?;
        let mut check = vec![0; text.len()];
        file.read_exact(&mut check)?;
        if check != text.as_bytes() {
            return Err(io::Error::other(tr!(InvalidSettings)));
        }
        drop(file);
        let to = wide(path);
        retry_io(|| {
            if unsafe {
                MoveFileExW(
                    from.as_ptr(),
                    to.as_ptr(),
                    MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
                )
            } == 0
            {
                Err(io::Error::last_os_error())
            } else {
                Ok(())
            }
        })
    })();
    if result.is_err() {
        unsafe { DeleteFileW(from.as_ptr()) };
    }
    result
}

fn valid_component(name: &str) -> bool {
    let first = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_uppercase();
    let port = first
        .strip_prefix("COM")
        .or_else(|| first.strip_prefix("LPT"));
    !name.trim().is_empty()
        && name.encode_utf16().count() <= 255
        && !name.contains(['<', '>', ':', '"', '/', '\\', '|', '?', '*'])
        && !name
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        && !name.ends_with([' ', '.'])
        && !matches!(
            first.as_str(),
            "CON" | "NUL" | "PRN" | "AUX" | "CONIN$" | "CONOUT$"
        )
        && !port.is_some_and(|n| {
            n.chars().count() == 1
                && n.ends_with(|c: char| c.is_ascii_digit() || matches!(c, '¹' | '²' | '³'))
        })
}
pub fn valid_folder(path: &Path) -> bool {
    let Some(s) = path.to_str() else { return false };
    let b = s.as_bytes();
    b.len() >= 3
        && b.len() <= 8192
        && b[0].is_ascii_alphabetic()
        && b[1] == b':'
        && matches!(b[2], b'/' | b'\\')
        && s[3..]
            .split(['/', '\\'])
            .all(|part| part.is_empty() || valid_component(part))
}
fn stem(pattern: &str, kind: &str, t: SYSTEMTIME) -> Result<String, String> {
    if pattern.len() > 1024 {
        return Err(tr!(BadTemplate).into());
    }
    let name = pattern
        .replace(
            "{date}",
            &format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay),
        )
        .replace(
            "{time}",
            &format!(
                "{:02}{:02}{:02}-{:03}",
                t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
            ),
        )
        .replace("{kind}", kind);
    if !valid_component(&name) || name.encode_utf16().count() > 180 || name.contains(['{', '}']) {
        return Err(tr!(BadTemplate).into());
    }
    Ok(name)
}
fn retry_io<T>(mut f: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    for ms in [15, 45, 100] {
        match f() {
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
                ) || matches!(e.raw_os_error(), Some(32 | 33)) =>
            {
                std::thread::sleep(std::time::Duration::from_millis(ms))
            }
            result => return result,
        }
    }
    f()
}
impl Config {
    pub fn bindings(&self) -> Result<[crate::hotkey::Binding; 5], String> {
        crate::hotkey::parse(&self.keys)
    }
    pub fn validate(&self) -> Result<(), String> {
        self.bindings()?;
        if !matches!(self.fps, 30 | 60)
            || self.keys.len() > 256
            || self.keys.contains(['\r', '\n'])
            || !crate::i18n::LANGUAGES
                .iter()
                .any(|lang| lang.code == self.language)
        {
            return Err(tr!(InvalidSettings).into());
        }
        stem(&self.pattern, "region", SYSTEMTIME::default())?;
        if !valid_folder(&self.dir) {
            return Err(tr!(FolderPath).into());
        }
        if !(self.copy || self.save) {
            return Err(tr!(ChooseAction).into());
        }
        Ok(())
    }
    pub fn create(&self, kind: &str, ext: &str) -> io::Result<(File, PathBuf)> {
        self.create_with(kind, ext, |path| {
            OpenOptions::new().create_new(true).write(true).open(path)
        })
    }
    pub fn create_with<T>(
        &self,
        kind: &str,
        ext: &str,
        open: impl Fn(&Path) -> io::Result<T>,
    ) -> io::Result<(T, PathBuf)> {
        if !valid_folder(&self.dir) || !matches!(ext, "png" | "mp4" | "gif") {
            return Err(io::Error::other(tr!(FolderPath)));
        }
        let name = stem(&self.pattern, kind, now()).map_err(io::Error::other)?;
        retry_io(|| std::fs::create_dir_all(&self.dir))?;
        for i in 0..10000 {
            let suffix = if i == 0 {
                String::new()
            } else {
                format!("_{i}")
            };
            let path = self.dir.join(format!("{name}{suffix}.{ext}"));
            match retry_io(|| open(&path)) {
                Ok(f) => return Ok((f, path)),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::other(tr!(ManyNames)))
    }
    pub fn encode(&self) -> String {
        let mut text = format!(
            "{}\n{}\n{}\n{} {} {} {} {} {} {}{}\n{}\n",
            self.dir.display(),
            self.pattern,
            self.keys,
            self.copy,
            self.save,
            self.edit,
            self.toast,
            self.history,
            self.fps,
            self.hevc,
            if self.cursor { "" } else { " false" },
            self.language
        );
        self.appearance.append(&mut text);
        text
    }
    pub fn write(&self, path: &Path) -> io::Result<()> {
        self.validate().map_err(io::Error::other)?;
        let text = self.encode();
        if text.len() as u64 > MAX_SETTINGS {
            return Err(io::Error::other(tr!(InvalidSettings)));
        }
        match Self::read_one(path) {
            Ok((_, previous)) => {
                if previous == text {
                    return Ok(());
                }
                let backup = path.with_added_extension("bak");
                if let Err(e) = settings_file(&backup)
                    && e.kind() != io::ErrorKind::NotFound
                {
                    return Err(e);
                }
                replace_settings(&backup, &previous)?;
            }
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::NotFound | io::ErrorKind::InvalidData
                ) => {}
            Err(e) => return Err(e),
        }
        replace_settings(path, &text)
    }
    pub fn read(path: &Path) -> io::Result<Self> {
        match Self::read_one(path) {
            Err(e) if e.kind() == io::ErrorKind::InvalidData => {
                Self::read_one(&path.with_added_extension("bak")).map_err(|_| e)
            }
            result => result,
        }
        .map(|(config, _)| config)
    }
    fn read_one(path: &Path) -> io::Result<(Self, String)> {
        use std::io::Read;
        let mut raw = String::new();
        settings_file(path)?
            .take(MAX_SETTINGS + 1)
            .read_to_string(&mut raw)?;
        let config = Self::parse(&raw)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, tr!(InvalidSettings)))?;
        Ok((config, raw))
    }
    fn parse(raw: &str) -> Option<Self> {
        if raw.len() as u64 > MAX_SETTINGS || raw.contains('\0') {
            return None;
        }
        let mut it = raw.trim_start_matches('\u{feff}').lines();
        let dir = Path::new(it.next()?);
        let pattern = it.next()?;
        let keys = it.next()?;
        let mut flags = it.next()?.split_whitespace();
        let mut c = Self::default();
        let valid_dir = valid_folder(dir);
        if valid_dir {
            c.dir = dir.into();
        }
        if stem(pattern, "region", SYSTEMTIME::default()).is_ok() {
            c.pattern = pattern.into();
        }
        if keys.len() <= 256
            && !keys.contains('\r')
            && let Some(keys) = crate::hotkey::restore(keys)
        {
            c.keys = keys;
        } else if !valid_dir && !flags.clone().take(5).any(|s| matches!(s, "true" | "false")) {
            return None;
        }
        let flag = |s: Option<&str>, default| s.and_then(|s| s.parse().ok()).unwrap_or(default);
        c.copy = flag(flags.next(), c.copy);
        c.save = flag(flags.next(), c.save) || !c.copy;
        c.edit = flag(flags.next(), c.edit);
        c.toast = flag(flags.next(), c.toast);
        c.history = flag(flags.next(), c.history);
        if let Some(60..) = flags.next().and_then(|s| s.parse::<u32>().ok()) {
            c.fps = 60;
        }
        c.hevc = flag(flags.next(), c.hevc);
        c.cursor = flag(flags.next(), c.cursor);
        c.language = crate::i18n::LANGUAGES[crate::i18n::index(it.next().unwrap_or("en"))]
            .code
            .into();
        c.appearance = Appearance::parse(it.next().unwrap_or_default())?;
        if flags.next().is_some() || it.any(|s| !s.is_empty()) {
            return None;
        }
        Some(c)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn test_path(name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tmp")
            .join(format!(
                "{name}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("glimvo.ini")
    }

    #[test]
    fn atomic_save_replaces_file_and_survives_a_locked_destination() {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::*;
        let path = test_path("atomic");
        let file_id = || {
            let file = File::open(&path).unwrap();
            let mut info = BY_HANDLE_FILE_INFORMATION::default();
            assert_ne!(
                unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) },
                0
            );
            (info.nFileIndexHigh, info.nFileIndexLow)
        };
        let mut c = Config::default();
        c.write(&path).unwrap();
        let first = file_id();
        c.pattern = "new".into();
        c.write(&path).unwrap();
        assert_ne!(file_id(), first);
        assert_eq!(Config::read(&path).unwrap(), c);
        let lock = settings_file(&path).unwrap();
        let expected = c.encode();
        c.pattern = "blocked".into();
        assert!(c.write(&path).is_err());
        drop(lock);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), expected);
        assert_eq!(
            std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
            2
        );
    }

    #[test]
    fn fallback_only_for_corrupted_settings() {
        let path = test_path("recovery");
        let bak = path.with_added_extension("bak");
        let mut c = Config {
            language: "ar".into(),
            ..Config::default()
        };
        c.write(&path).unwrap();
        c.pattern = "previous".into();
        c.write(&path).unwrap();
        let good = c.clone();
        c.pattern = "latest".into();
        c.write(&path).unwrap();
        assert_eq!(Config::read(&bak).unwrap(), good);
        std::fs::write(&path, c.encode().replace(" 30 ", " bad ")).unwrap();
        assert_eq!(Config::read(&path).unwrap(), c);
        for bad in [b"broken".as_slice(), b"bad\nbad\nbad\nbad", b"\xff", b"\0"] {
            std::fs::write(&path, bad).unwrap();
            assert_eq!(Config::read(&path).unwrap(), good);
        }
        c.write(&path).unwrap();
        assert_eq!(Config::read(&bak).unwrap(), good);
        assert_eq!(Config::read(&path).unwrap(), c);
        let missing = path.with_file_name("missing.ini");
        good.write(&missing.with_added_extension("bak")).unwrap();
        assert_eq!(
            Config::read(&missing).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
        let link = path.with_file_name("alias.ini");
        if std::fs::hard_link(&path, link).is_ok() {
            assert!(Config::read(&path).is_err());
            assert!(c.write(&path).is_err());
        }
    }

    #[test]
    fn invalid_fields_do_not_reset_other_preferences() {
        let c = Config::parse("bad\nshot_{date}\nbroken\nfalse false true typo false 120 true\nar\nappearance=light,bad").unwrap();
        let default = Config::default();
        assert_eq!(c.dir, default.dir);
        assert_eq!(c.pattern, "shot_{date}");
        assert_eq!(c.keys, default.keys);
        assert!(c.save && !c.copy && c.edit && c.toast && !c.history && c.hevc);
        assert_eq!(c.language, "ar");
        assert_eq!(c.fps, 60);
        assert_eq!(c.appearance.scheme, Scheme::Light);
        c.validate().unwrap();
        let short = Config::parse("D:\\shots\nbad:\nF1 F2 F3 F4 F5\ntrue false\nunknown").unwrap();
        assert_eq!(short.dir, Path::new(r"D:\shots"));
        assert_eq!(short.keys, "F1 F2 F3 F4 F5");
        assert_eq!(short.pattern, default.pattern);
        assert_eq!(short.language, "en");
        assert!(!short.save && short.copy && short.history);
        assert_eq!(short.fps, 30);
        let repaired = Config::parse("D:\\shots\npic\nF1 broken F3 F1 F5\ntrue true").unwrap();
        assert_eq!(repaired.keys, "F1 Shift+PrtScr F3 Ctrl+Shift+R F5");
        repaired.validate().unwrap();
    }

    #[test]
    fn path_rules() {
        for path in [
            r"C:\folder\..\other",
            r"C:\a\CON.txt",
            r"C:\a\.. ",
            r"C:\a:stream",
            r"\\?\C:\tmp",
            r"\\host\share",
            r"relative\file",
            r"C:\bad.",
        ] {
            assert!(!valid_folder(Path::new(path)), "{path}")
        }
        assert!(valid_folder(Path::new(r"D:\صور\Screens & Clips")));
        for s in [
            "CONOUT$",
            "com¹.txt",
            "lpt²",
            "a\u{202e}b",
            "nul .png",
            "{kind}:ads",
        ] {
            assert!(preview(s, SYSTEMTIME::default()).is_err())
        }
    }
    #[test]
    fn bounded_preferences() {
        let raw = Config::default().encode();
        assert!(Config::parse(&format!("{raw}extra")).is_none());
        assert!(Config::parse(&"x".repeat(MAX_SETTINGS as usize + 1)).is_none());
        assert!(Config::parse(&raw.replace("true", "true\0")).is_none());
    }
    #[test]
    fn recording_preferences() {
        let c = Config::default();
        let old = c.encode().replace(" true 30 false\n", "\n");
        assert_eq!(Config::parse(&old), Some(c.clone()));
        assert!(c.history && !c.hevc && c.cursor && c.fps == 30);
        let custom = Config {
            history: false,
            cursor: false,
            fps: 60,
            hevc: true,
            ..c
        };
        assert_eq!(Config::parse(&custom.encode()), Some(custom.clone()));
        assert_eq!(
            Config::parse(&custom.encode().replace(" 60 ", " 120 ")),
            Some(custom)
        );
    }
    #[test]
    fn appearance_round_trip() {
        let mut c = Config::default();
        let legacy = c.encode();
        assert_eq!(legacy.lines().count(), 5);
        assert_eq!(Config::parse(&legacy), Some(c.clone()));
        for scheme in Appearance::SCHEMES {
            for accent in Appearance::ACCENTS {
                c.appearance = Appearance { scheme, accent };
                assert_eq!(Config::parse(&c.encode()), Some(c.clone()));
            }
        }
        for (value, scheme, accent) in [
            ("light,bad", Scheme::Light, Accent::Violet),
            ("other,rose", Scheme::Dark, Accent::Rose),
            ("light,rose,blue", Scheme::Light, Accent::Violet),
        ] {
            let parsed = Config::parse(&format!("{legacy}appearance={value}")).unwrap();
            assert_eq!(parsed.appearance, Appearance { scheme, accent });
        }
        assert!(Config::parse(&format!("{legacy}appearance=dark,blue\nextra")).is_none());
    }
    #[test]
    fn language_settings() {
        let c = Config {
            language: "ar".into(),
            ..Default::default()
        };
        assert_eq!(Config::parse(&c.encode()), Some(c.clone()));
        assert_eq!(
            Config::parse(c.encode().trim_end_matches("ar\n"))
                .unwrap()
                .language,
            "en"
        );
    }
    #[test]
    fn image_limits() {
        assert_eq!(pixel_bytes(8000, 8000), Some(256000000));
        for (w, h) in [
            (0, 1),
            (-1, 1),
            (i32::MAX, i32::MAX),
            (8001, 8000),
            (32768, 2),
        ] {
            assert!(pixel_bytes(w, h).is_none())
        }
        let bad = Shot {
            redacted: false,
            w: 4,
            h: 2,
            data: vec![9; 4],
        };
        assert!(bad.png(Vec::new()).is_err());
        assert!(bad.duplicate().is_err());
        let distant = Area {
            x: i32::MAX,
            y: 0,
            w: 6,
            h: 1,
        };
        assert!(
            distant
                .clip(Area {
                    x: i32::MIN,
                    ..distant
                })
                .is_none()
        );
    }
    #[test]
    fn transient_retry() {
        let mut n = 0;
        let result = retry_io(|| {
            n += 1;
            if n < 2 {
                Err(io::Error::from_raw_os_error(32))
            } else {
                Ok(n)
            }
        });
        assert_eq!(result.unwrap(), 2);
        let _ = retry_io(|| {
            n += 1;
            Err::<(), _>(io::Error::from(io::ErrorKind::PermissionDenied))
        });
        assert_eq!(n, 3);
    }
    #[test]
    fn live_template() {
        let time = SYSTEMTIME {
            wYear: 2026,
            wMonth: 12,
            wDay: 18,
            wHour: 13,
            wMinute: 5,
            ..Default::default()
        };
        assert_eq!(
            preview("{date}_{time}_{kind}", time).unwrap(),
            "2026-12-18_130500-000_region.png"
        );
        assert!(preview("{bad}", time).is_err());
    }
    #[test]
    fn clamped_window() {
        let desktop = Area::between((-1920, -300), (1920, 1080));
        for (a, b, x, y, w, h) in [
            ((-2230, -400), (-1820, 0), -1920, -300, 100, 300),
            ((1900, 1050), (2100, 1350), 1900, 1050, 20, 30),
            ((-100, 20), (200, 440), -100, 20, 300, 420),
        ] {
            assert_eq!(desktop.clip(Area::between(a, b)), Some(Area { x, y, w, h }));
        }
        assert!(desktop.clip(Area::between((2000, 1), (2100, 60))).is_none())
    }
    #[test]
    fn reversed() {
        assert_eq!(
            Area::between((3, 5), (-2, -9)),
            Area {
                x: -2,
                y: -9,
                w: 5,
                h: 14
            }
        )
    }
    #[test]
    fn monitors() {
        let desk = Area {
            x: -1920,
            y: 0,
            w: 3840,
            h: 1080,
        };
        assert_eq!(
            desk.clip(Area::between((-2000, -30), (-20, 10)))
                .map(|r| r.w),
            Some(1900)
        );
        assert!(desk.clip(Area::between((1920, 0), (1930, 5))).is_none())
    }
    #[test]
    fn stride() {
        let s = Shot {
            redacted: false,
            w: 2,
            h: 2,
            data: (0..16).collect(),
        };
        assert_eq!(
            s.crop(Area::between((1, 0), (3, 2))).unwrap().data,
            [4, 5, 6, 7, 12, 13, 14, 15]
        );
    }
    #[test]
    fn config() {
        let c = Config::default();
        assert_eq!(Config::parse(&c.encode()), Some(c));
        assert!(Config::parse("broken").is_none())
    }
    #[test]
    fn names() {
        for s in ["../oops", "Aux", "{bad}", "bad:", "CON.png", ".."] {
            assert!(stem(s, "x", SYSTEMTIME::default()).is_err())
        }
    }
    #[test]
    fn duplicates() {
        assert!(
            Config {
                keys: "f r F v g".into(),
                ..Default::default()
            }
            .bindings()
            .is_err()
        )
    }
}
