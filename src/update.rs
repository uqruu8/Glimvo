use super::*;
use std::{
    ffi::c_void,
    ptr::null,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use windows_sys::{Win32::Networking::WinHttp::*, w};

static CHECKING: AtomicBool = AtomicBool::new(false);
const CURRENT: &str = env!("CARGO_PKG_VERSION");
const TIMEOUT: Duration = Duration::from_secs(5);
type Version = [u32; 3];

fn version(text: &str) -> Option<Version> {
    let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
    let mut numbers = [0; 3];
    for number in &mut numbers {
        let part = parts.next()?;
        if !part.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *number = part.parse().ok()?;
    }
    parts.next().is_none().then_some(numbers)
}

fn release(body: &str) -> Option<Version> {
    const KEY: &[u8] = br#""tag_name""#;
    let offset = body.as_bytes().windows(KEY.len()).position(|s| s == KEY)?;
    let value = &body[offset + KEY.len()..];
    let value = value.trim_start().strip_prefix(':')?.trim_start();
    let (tag, _) = value.strip_prefix('"')?.split_once('"')?;
    version(tag)
}

struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void) -> Option<Self> {
        if raw.is_null() { None } else { Some(Self(raw)) }
    }

    fn set_timeout(&self, start: Instant) -> bool {
        let ms = TIMEOUT.saturating_sub(start.elapsed()).as_millis() as i32;
        ms > 0 && unsafe { WinHttpSetTimeouts(self.0, ms, ms, ms, ms) != 0 }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn latest() -> Option<Version> {
    unsafe {
        let start = Instant::now();
        let session = Handle::new(WinHttpOpen(
            wide(concat!("Glimvo/", env!("CARGO_PKG_VERSION"))).as_ptr(),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            null(),
            null(),
            0,
        ))?;
        if !session.set_timeout(start) {
            return None;
        }
        let connection = Handle::new(WinHttpConnect(
            session.0,
            w!("api.github.com"),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            w!("/repos/uqruu8/Glimvo/releases/latest"),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let disabled = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_COOKIES;
        let mut status = 0u32;
        let mut size = size_of::<u32>() as u32;
        if WinHttpSetOption(
            request.0,
            WINHTTP_OPTION_DISABLE_FEATURE,
            (&raw const disabled).cast(),
            size,
        ) == 0
            || WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0
            || !request.set_timeout(start)
            || WinHttpReceiveResponse(request.0, null_mut()) == 0
            || WinHttpQueryHeaders(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&raw mut status).cast(),
                &mut size,
                null_mut(),
            ) == 0
            || status != 200
        {
            return None;
        }
        let mut buf = [0u8; 16384];
        let mut used = 0;
        while used < buf.len() && request.set_timeout(start) {
            let mut read = 0;
            let rest = &mut buf[used..];
            if WinHttpReadData(
                request.0,
                rest.as_mut_ptr().cast(),
                rest.len() as u32,
                &mut read,
            ) == 0
                || read == 0
                || start.elapsed() >= TIMEOUT
            {
                break;
            }
            used += read as usize;
            if let Ok(body) = str::from_utf8(&buf[..used])
                && let Some(tag) = release(body)
            {
                return Some(tag);
            }
        }
        None
    }
}

fn prompt(latest: Option<Version>) -> (String, u32) {
    match latest.zip(version(CURRENT)) {
        Some((tag @ [major, minor, patch], current)) if tag > current => (
            tr!(UpdateAvailable, format!("{major}.{minor}.{patch}")),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONINFORMATION,
        ),
        Some(_) => (tr!(UpToDate, CURRENT), MB_OK | MB_ICONINFORMATION),
        None => (
            tr!(UpdateFailed).into(),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
        ),
    }
}

fn message(latest: Option<Version>) {
    let (text, buttons) = prompt(latest);
    let answer = unsafe {
        MessageBoxW(
            null_mut(),
            wide(&text).as_ptr(),
            wide(tr!(CheckUpdates)).as_ptr(),
            buttons | MB_TOPMOST | dialog_flags(),
        )
    };
    if answer == IDYES
        && let Err(e) = folder::open_releases(null_mut())
    {
        alert(&e);
    }
}

pub fn start() -> Result<(), String> {
    if CHECKING.swap(true, Ordering::Relaxed) {
        return Ok(());
    }
    std::thread::Builder::new()
        .spawn(|| {
            message(latest());
            CHECKING.store(false, Ordering::Relaxed);
        })
        .map(drop)
        .map_err(|e| {
            CHECKING.store(false, Ordering::Relaxed);
            tr!(WorkerError, e)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn offers_browser_only_for_updates_and_errors() {
        for lang in ["en", "ar"] {
            i18n::select(lang);
            for tag in [version(CURRENT), Some([0, 0, 0])] {
                let (text, flags) = prompt(tag);
                assert_eq!(text, tr!(UpToDate, CURRENT));
                assert_eq!(flags & MB_YESNO, 0);
            }
            for tag in [None, Some([999, 0, 0])] {
                let (text, flags) = prompt(tag);
                assert!(!text.contains("{}"));
                assert_ne!(flags & MB_YESNO, 0);
                assert_ne!(flags & MB_DEFBUTTON2, 0);
            }
        }
    }

    #[test]
    fn parses_release_tags() {
        assert_eq!(
            release(r#"{"tag_name" : "v1.20.3","url":"ignored"}"#),
            Some([1, 20, 3])
        );
        assert_eq!(release("{\"tag_name\":\n\"2.0.0\"}"), Some([2, 0, 0]));
        for body in [
            r#"{"name":"v2.0.0"}"#,
            r#"{"tag_name":null}"#,
            r#"{"tag_name":"v1.0.0"#,
        ] {
            assert_eq!(release(body), None);
        }
    }

    #[test]
    fn compares_numeric_versions() {
        assert!(version("v1.10.0").unwrap() > version("1.9.99").unwrap());
        assert!(version("v1.0.1").unwrap() > version("1.0.0").unwrap());
        assert!(version("v1.99.9").unwrap() < version("2.0.0").unwrap());
        assert_eq!(version("v1.0.0"), version("1.0.0"));
        for tag in [
            "v1.2",
            "1.2.3.4",
            "1.2.3-rc",
            "+1.2.3",
            "1..2",
            "4294967296.0.0",
        ] {
            assert_eq!(version(tag), None);
        }
    }
}
