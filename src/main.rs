#![windows_subsystem = "windows"]
#![allow(unsafe_op_in_unsafe_fn)]
mod i18n;
macro_rules! tr {
    ($id:ident) => {
        crate::i18n::text(crate::i18n::Key::$id)
    };
    ($id:ident,$arg:expr) => {
        tr!($id).replacen("{}", &($arg).to_string(), 1)
    };
}
use std::sync::Arc;
mod clipboard;
mod editor;
mod folder;
mod hotkey;
mod model;
mod record;
mod screen;
mod settings;
mod ui;
mod update;
use model::*;
use screen::{scroll, selector::View};
use std::{
    ptr::null_mut,
    sync::mpsc::{self, Sender},
};
use ui::{icon, pin, theme, toast};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
const LEAVE: u32 = 0x2a3;
const TRAY: u32 = WM_APP + 1;
const CHECK_UPDATES: usize = 15;
const EVENT: u32 = WM_APP + 2;
const DONE: u32 = WM_APP + 3;
const RESTORE_TRAY: u32 = WM_APP + 4;
static TASKBAR: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
const CLASS: *const u16 = windows_sys::w!("Glimvo.Desktop.1");
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn last() -> String {
    tr!(SystemError, std::io::Error::last_os_error())
}
fn dialog_flags() -> u32 {
    if i18n::rtl() {
        MB_RTLREADING | MB_RIGHT
    } else {
        0
    }
}
fn alert(s: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(s).as_ptr(),
            windows_sys::w!("Glimvo"),
            MB_OK | MB_ICONWARNING | MB_TOPMOST | dialog_flags(),
        );
    }
}
#[cfg(test)]
fn settings_path() -> std::path::PathBuf {
    static PATH: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tmp")
            .join(format!(
                "settings-{}-{}.ini",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ))
    })
    .clone()
}
#[cfg(not(test))]
fn settings_path() -> std::path::PathBuf {
    std::env::current_exe()
        .unwrap_or_default()
        .with_file_name("glimvo.ini")
}
thread_local! {
    static UPDATE_READY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        WM_QUERYENDSESSION if l as u32 & ENDSESSION_CLOSEAPP != 0 => UPDATE_READY.get() as isize,
        WM_ENDSESSION if w != 0 && l as u32 & ENDSESSION_CLOSEAPP != 0 => {
            PostMessageW(hwnd, EVENT, WM_CLOSE as _, 0);
            0
        }
        n if n >= 0xc000 && TASKBAR.get() == Some(&n) => {
            PostMessageW(hwnd, RESTORE_TRAY, 0, 0);
            0
        }
        WM_DISPLAYCHANGE | WM_POWERBROADCAST
            if msg == WM_DISPLAYCHANGE || w == PBT_APMSUSPEND as usize =>
        {
            PostMessageW(hwnd, EVENT, msg as _, 0);
            (msg == WM_POWERBROADCAST) as isize
        }
        WM_DRAWITEM
            if l != 0
                && theme::button(
                    &*(l as *const windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT),
                ) =>
        {
            1
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            theme::control(w as _, msg)
        }
        WM_ERASEBKGND if GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_POPUP == 0 => {
            theme::background(hwnd, w as _);
            1
        }
        WM_EXITSIZEMOVE | WM_DPICHANGED => {
            PostMessageW(hwnd, EVENT, WM_DPICHANGED as _, 0);
            InvalidateRect(hwnd, null_mut(), 1);
            0
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            BeginPaint(hwnd, &mut ps);
            EndPaint(hwnd, &ps);
            PostMessageW(hwnd, EVENT, WM_PAINT as _, 0);
            0
        }
        WM_ERASEBKGND if GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_POPUP != 0 => 1,
        WM_SETCURSOR
            if GetWindowLongW(hwnd, GWL_STYLE) as u32
                & (WS_POPUP | WS_BORDER | WS_CLIPCHILDREN)
                == WS_POPUP =>
        {
            SetCursor(LoadCursorW(null_mut(), IDC_CROSS));
            1
        }
        LEAVE | WM_CAPTURECHANGED | WM_TIMER | WM_KILLFOCUS | WM_SIZE | WM_CLOSE | WM_COMMAND
        | WM_HOTKEY | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEMOVE | WM_RBUTTONUP | WM_KEYDOWN
        | TRAY => {
            PostMessageW(
                hwnd,
                EVENT,
                msg as _,
                if msg == TRAY || matches!(msg, WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEMOVE) {
                    l
                } else {
                    w as _
                },
            );
            0
        }
        _ => DefWindowProcW(hwnd, msg, w, l),
    }
}
unsafe fn window(title: &str, style: u32, ex: u32, r: Area) -> Result<HWND, String> {
    let hwnd = CreateWindowExW(
        ex,
        CLASS,
        wide(title).as_ptr(),
        style,
        r.x,
        r.y,
        r.w,
        r.h,
        null_mut(),
        null_mut(),
        GetModuleHandleW(null_mut()),
        null_mut(),
    );
    if hwnd.is_null() {
        Err(last())
    } else {
        Ok(hwnd)
    }
}
enum Tray<'a> {
    Idle,
    Recording(u64),
    Scrolling(&'a str),
    Remove,
}
fn tray(hwnd: HWND, op: u32, state: Tray<'_>) -> bool {
    let timed;
    let tip = match state {
        Tray::Idle => tr!(IdleTip),
        Tray::Recording(t) => {
            timed = tr!(RecordingTip, format!("{:02}:{:02}", t / 60, t % 60));
            &timed
        }
        Tray::Scrolling(t) => t,
        Tray::Remove => "",
    };
    unsafe {
        let tip_only = op == NIM_MODIFY && matches!(state, Tray::Recording(1..));
        let icon = if tip_only || op == NIM_DELETE {
            null_mut()
        } else {
            icon::make(matches!(state, Tray::Recording(_)))
        };
        let mut n = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as _,
            hWnd: hwnd,
            uID: 1,
            uFlags: if tip_only {
                NIF_TIP
            } else {
                NIF_ICON | NIF_TIP | NIF_MESSAGE
            },
            uCallbackMessage: TRAY,
            hIcon: icon,
            ..Default::default()
        };
        for (dst, src) in n.szTip.iter_mut().take(127).zip(tip.encode_utf16()) {
            *dst = src
        }
        let success = Shell_NotifyIconW(op, &n) != 0;
        if !icon.is_null() {
            DestroyIcon(icon);
        }
        success
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Job {
    Window,
    Recording,
    Capture,
    Edit,
}
enum Completion {
    Finished(Job, Result<(), String>, Option<toast::Preview>),
    Review(Shot),
    Codecs,
}
fn confirm_discard(owner: HWND, message: &str) -> bool {
    unsafe {
        MessageBoxW(
            owner,
            wide(message).as_ptr(),
            windows_sys::w!("Glimvo"),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION | MB_TOPMOST | dialog_flags(),
        ) == IDYES
    }
}
struct Recording {
    stop: Sender<()>,
    started: std::time::Instant,
    format: &'static str,
}
impl Recording {
    fn label(&self) -> String {
        let seconds = self.started.elapsed().as_secs();
        format!(
            "{}\t{} {:02}:{:02}",
            tr!(Stop),
            self.format,
            seconds / 60,
            seconds % 60
        )
    }
}
struct App {
    toast: Option<toast::Toast>,
    generation: u64,
    busy: u8,
    last_region: Option<Area>,
    exporting: bool,
    reviewing: bool,
    scroll: Option<scroll::Scroll>,
    pin: Option<pin::Pin>,
    settings: Option<settings::Settings>,
    editor: Option<editor::Editor>,
    send: Sender<Completion>,
    recording: Option<Recording>,
    hwnd: HWND,
    c: Config,
    view: Option<View>,
    jobs: usize,
    quit: bool,
}
impl App {
    fn new(hwnd: HWND, c: Config, send: Sender<Completion>) -> Self {
        ui::set_look(c.appearance);
        Self {
            busy: 0,
            last_region: None,
            exporting: false,
            reviewing: false,
            toast: None,
            generation: 0,
            scroll: None,
            pin: None,
            settings: None,
            editor: None,
            send,
            recording: None,
            hwnd,
            c,
            view: None,
            jobs: 0,
            quit: false,
        }
    }
    fn ready_for_update(&self) -> bool {
        self.jobs == 0
            && self.scroll.is_none()
            && self.view.is_none()
            && self.editor.is_none()
            && self.settings.is_none()
            && self.recording.is_none()
    }
    fn finish_edit(&mut self, ok: bool) {
        self.exporting = false;
        if ok {
            self.editor = None;
        } else if let Some(ed) = &self.editor {
            self.quit = false;
            unsafe { ed.p.show() }
        }
    }
    unsafe fn tray_menu(&self) -> Result<HMENU, String> {
        let keys = self.c.bindings()?;
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return Err(last());
        }
        if let Some(s) = &self.scroll {
            AppendMenuW(
                menu,
                MF_STRING,
                1,
                wide(&format!("{}\t{}", tr!(Append), keys[0])).as_ptr(),
            );
            AppendMenuW(
                menu,
                MF_STRING,
                11,
                wide(&tr!(FinishScroll, s.parts)).as_ptr(),
            );
            AppendMenuW(menu, MF_STRING, 12, wide(tr!(DiscardScroll)).as_ptr());
        } else {
            if let Some(rec) = &self.recording {
                AppendMenuW(menu, MF_STRING, 4, wide(&rec.label()).as_ptr());
                AppendMenuW(menu, MF_SEPARATOR, 0, null_mut());
            }
            for (i, title) in [tr!(Region), tr!(Desktop), tr!(Window), tr!(Video), tr!(Gif)]
                .iter()
                .enumerate()
            {
                if i >= 3 && self.recording.is_some() {
                    continue;
                }
                AppendMenuW(
                    menu,
                    MF_STRING,
                    i + 1,
                    wide(&format!(
                        "{title}\t{}{}",
                        if self.busy & (1 << i) != 0 { "! " } else { "" },
                        keys[i]
                    ))
                    .as_ptr(),
                );
            }
            if self.recording.is_none() {
                AppendMenuW(menu, MF_STRING, 10, wide(tr!(Scroll)).as_ptr());
            }
        }
        AppendMenuW(menu, MF_SEPARATOR, 0, null_mut());
        for (id, text) in [
            (8, tr!(SelectEdit)),
            (14, tr!(LastRegion)),
            (6, tr!(Open)),
            (7, tr!(SettingsMenu)),
            (CHECK_UPDATES, tr!(CheckUpdates)),
            (13, tr!(About)),
            (9, tr!(Exit)),
        ] {
            if self.scroll.is_none() || matches!(id, 6 | 9) {
                if id == 7 {
                    AppendMenuW(menu, MF_SEPARATOR, 0, null_mut());
                }
                let flags = if id == 14 && self.last_region.is_none() {
                    MF_GRAYED
                } else {
                    MF_STRING
                };
                let title = if id == 13 {
                    format!("{text}  {}", env!("CARGO_PKG_VERSION"))
                } else if id == 7 && self.busy != 0 {
                    format!("!  {text}   ·   {}", tr!(HotkeyBusy))
                } else {
                    text.to_string()
                };
                AppendMenuW(menu, flags, id, wide(&title).as_ptr());
            }
        }
        Ok(menu)
    }
    unsafe fn menu(&mut self) -> Result<(), String> {
        let menu = self.tray_menu()?;
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        SetForegroundWindow(self.hwnd);
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | if i18n::rtl() { TPM_LAYOUTRTL } else { 0 },
            pt.x,
            pt.y,
            0,
            self.hwnd,
            null_mut(),
        );
        DestroyMenu(menu);
        PostMessageW(self.hwnd, WM_NULL, 0, 0);
        match id as usize {
            0 => Ok(()),
            CHECK_UPDATES => update::start(),
            command => self.run(command),
        }
    }
    unsafe fn run(&mut self, id: usize) -> Result<(), String> {
        if id == 9
            && !self.quit
            && (self.scroll.is_some() || self.reviewing || self.editor.is_some() && !self.exporting)
            && !confirm_discard(null_mut(), tr!(ConfirmExit))
        {
            return Ok(());
        }
        if (id == 4 || id == 5 || id == 9)
            && let Some(rec) = &self.recording
        {
            let _ = rec.stop.send(());
            if id == 9 {
                self.quit = true
            }
            return Ok(());
        }
        if id == 9 {
            self.view = None;
            self.quit = true;
            return Ok(());
        }
        if matches!(id, 1..=5 | 7 | 8 | 10 | 14) {
            self.generation = self.generation.wrapping_add(1);
            if self.toast.take().is_some() {
                windows_sys::Win32::Graphics::Dwm::DwmFlush();
            }
        }
        if self.reviewing && matches!(id, 1..=3 | 8 | 10 | 14) {
            return Err(tr!(Busy).into());
        }
        if self.exporting && matches!(id, 1..=3 | 8 | 10 | 14) {
            return Err(tr!(Saving).into());
        }
        if self.view.is_some() || self.quit {
            return Ok(());
        }
        if id == 6 {
            return folder::open(&self.c.dir);
        }
        if let Some(session) = &mut self.scroll {
            match id {
                1 => {
                    windows_sys::Win32::Graphics::Dwm::DwmFlush();
                    let tip = if session.append(screen::grab(session.area)?)? {
                        tr!(ScrollCount, session.parts)
                    } else {
                        tr!(NoChange).to_owned()
                    };
                    tray(self.hwnd, NIM_MODIFY, Tray::Scrolling(&tip));
                }
                11 | 12 => {
                    if let Some(s) = self.scroll.take() {
                        tray(self.hwnd, NIM_MODIFY, Tray::Idle);
                        if id == 11 {
                            self.editor = Some(editor::Editor::new(s.image, "scroll")?)
                        }
                    }
                }
                _ => {}
            }
            return Ok(());
        }
        if (matches!(id, 3 | 8 | 10) || (matches!(id, 1..=2 | 14) && self.c.edit))
            && let Some(ed) = &self.editor
        {
            ed.p.show();
            return Err(tr!(FinishFirst).into());
        }
        match id {
            13 => {
                MessageBoxW(
                    self.hwnd,
                    wide(&tr!(AboutText, env!("CARGO_PKG_VERSION"))).as_ptr(),
                    wide(tr!(About)).as_ptr(),
                    MB_OK | MB_TOPMOST | dialog_flags(),
                );
            }
            1 | 3 | 4 | 5 | 8 | 10 => self.view = Some(View::select(id, self.last_region)?),
            2 => self.after(screen::grab(screen::desktop())?, "desktop")?,
            14 => {
                let r = self
                    .last_region
                    .and_then(|r| screen::desktop().clip(r))
                    .ok_or(tr!(NoRegion))?;
                self.after(screen::grab(r)?, "region")?
            }
            7 => {
                if let Some(p) = &self.settings {
                    p.show()
                } else {
                    let p = settings::Settings::new(&self.c)?;
                    p.display_keys(self.busy);
                    p.show();
                    self.settings = Some(p)
                }
            }

            _ => {}
        }
        Ok(())
    }
    fn choose_window(&mut self, index: usize) -> Result<(), String> {
        let Some(view) = &self.view else {
            return Ok(());
        };
        let Some(target) = view.windows.get(index) else {
            return Ok(());
        };
        let window = target.window;
        if view.action == 3 {
            let fallback = view.shot.region(target.area)?;
            let available = window.bounds(view.r).is_some();
            self.view = None;
            if !available {
                self.editor = Some(unsafe { editor::Editor::new(fallback, "window")? });
                return Ok(());
            }
            if self.c.edit {
                self.worker(move || {
                    Completion::Review(
                        window
                            .snapshot(fallback)
                            .unwrap_or_else(std::convert::identity),
                    )
                })?;
            } else {
                self.export("window", Job::Window, move || {
                    window.snapshot(fallback).map(Arc::new)
                })?;
            }
            self.reviewing = true;
            Ok(())
        } else {
            let gif = view.action == 5;
            let desk = view.r;
            self.view = None;
            let area = window.bounds(desk).ok_or(tr!(WindowGone))?;
            self.record(area, gif, Some(window))
        }
    }
    fn record(
        &mut self,
        r: Area,
        gif: bool,
        window: Option<screen::WindowRef>,
    ) -> Result<(), String> {
        let (tx, rx) = mpsc::channel();
        let c = self.c.clone();
        self.worker(move || {
            Completion::Finished(Job::Recording, record::run(c, r, window, gif, rx), None)
        })?;
        self.recording = Some(Recording {
            stop: tx,
            started: std::time::Instant::now(),
            format: if gif { "GIF" } else { "MP4" },
        });
        tray(self.hwnd, NIM_MODIFY, Tray::Recording(0));
        unsafe {
            SetTimer(self.hwnd, 2, 1000, None);
        }
        Ok(())
    }
    fn worker(&mut self, f: impl FnOnce() -> Completion + Send + 'static) -> Result<(), String> {
        let hwnd = self.hwnd as usize;
        let send = self.send.clone();
        std::thread::Builder::new()
            .spawn(move || {
                let _ = send.send(f());
                unsafe {
                    PostMessageW(hwnd as _, DONE, 0, 0);
                }
            })
            .map_err(|e| tr!(WorkerError, e))?;
        self.jobs += 1;
        Ok(())
    }
    fn after(&mut self, s: Shot, kind: &'static str) -> Result<(), String> {
        if self.c.edit {
            if self.editor.is_some() {
                return Err(tr!(FinishFirst).into());
            }
            self.editor = Some(unsafe { editor::Editor::new(s, kind)? });
            Ok(())
        } else {
            self.export(kind, Job::Capture, move || Ok(Arc::new(s)))
        }
    }
    fn export(
        &mut self,
        kind: &'static str,
        job: Job,
        image: impl FnOnce() -> Result<Arc<Shot>, Shot> + Send + 'static,
    ) -> Result<(), String> {
        if self.jobs >= 2 + usize::from(self.recording.is_some()) {
            return Err(tr!(Busy).into());
        }
        let c = self.c.clone();
        let owner = self.hwnd as usize;
        let ticket = c.copy.then(clipboard::reserve);
        let generation = self.generation;
        let show = c.toast && self.recording.is_none();
        self.worker(move || {
            let s = match image() {
                Ok(shot) => shot,
                Err(visible) => return Completion::Review(visible),
            };
            let png = ticket.and_then(|_| clipboard::png(&s));
            let copied = ticket.map_or(Ok(true), |id| {
                clipboard::copy(owner as _, &s, png.as_deref(), id, c.history)
            });
            let saved = if c.save {
                c.create(kind, "png")
                    .and_then(|(mut f, _)| match png {
                        Some(bytes) => std::io::Write::write_all(&mut f, &bytes),
                        None => s.png(f),
                    })
                    .map_err(|e| tr!(SaveError, e))
            } else {
                Ok(())
            };
            let preview = (show && matches!(copied, Ok(true))).then_some(toast::Preview {
                shot: s,
                kind,
                generation,
                directory: c.dir,
            });
            Completion::Finished(job, saved.and(copied.map(drop)), preview)
        })
    }
    unsafe fn event(&mut self, h: HWND, msg: u32, l: isize) -> Result<(), String> {
        if h == self.hwnd {
            match msg {
                TRAY if l == WM_RBUTTONUP as isize => self.menu()?,
                TRAY if l == WM_LBUTTONUP as isize => self.run(if self.scroll.is_some() {
                    11
                } else if self.recording.is_some() {
                    4
                } else {
                    1
                })?,
                WM_TIMER if l == 2 => {
                    if let Some(rec) = &self.recording {
                        tray(
                            self.hwnd,
                            NIM_MODIFY,
                            Tray::Recording(rec.started.elapsed().as_secs()),
                        );
                    }
                }
                WM_DISPLAYCHANGE | WM_POWERBROADCAST => {
                    if let Some(rec) = &self.recording {
                        let _ = rec.stop.send(());
                    }
                }
                WM_HOTKEY => self.run(l as _)?,
                WM_CLOSE => self.run(9)?,
                _ => {}
            }
        } else if let Some(t) = self.toast.as_mut().filter(|t| t.hwnd == h) {
            match msg {
                WM_PAINT => t.paint(),
                WM_MOUSEMOVE => t.moved(l),
                LEAVE => {
                    if !t.leave() {
                        self.toast = None
                    }
                }
                WM_TIMER if t.expires(l as usize) => self.toast = None,
                WM_RBUTTONUP | WM_CLOSE => self.toast = None,
                WM_LBUTTONUP => {
                    let Some(action) = t.action(l) else {
                        return Ok(());
                    };
                    let s = Arc::clone(&t.preview.shot);
                    let kind = t.preview.kind;
                    let dir = t.preview.directory.clone();
                    self.toast = None;
                    match action {
                        0 => {
                            let history = self.c.history;
                            let ticket = clipboard::reserve();
                            let owner = self.hwnd as usize;
                            self.worker(move || {
                                Completion::Finished(
                                    Job::Capture,
                                    clipboard::copy(
                                        owner as _,
                                        &s,
                                        clipboard::png(&s).as_deref(),
                                        ticket,
                                        history,
                                    )
                                    .map(drop),
                                    None,
                                )
                            })?
                        }
                        1 => {
                            if self.editor.is_some() {
                                return Err(tr!(FinishFirst).into());
                            }
                            self.editor = Some(editor::Editor::shared(s, kind)?)
                        }
                        2 => self.pin = Some(pin::Pin::show(&s)?),
                        _ => folder::open(&dir)?,
                    }
                }
                _ => {}
            }
        } else if let Some(pin) = self.pin.as_ref().filter(|p| p.hwnd == h) {
            match msg {
                WM_PAINT => pin.paint(),
                WM_LBUTTONDOWN => {
                    ReleaseCapture();
                    SendMessageW(h, WM_NCLBUTTONDOWN, HTCAPTION as _, 0);
                }
                WM_CLOSE | WM_RBUTTONUP => self.pin = None,
                WM_KEYDOWN if l == 27 => self.pin = None,
                _ => {}
            }
        } else if self.settings.as_ref().is_some_and(|p| p.hwnd == h) {
            self.preference_event(msg, l)?;
        } else if let Some(ed) = self.editor.as_mut().filter(|ed| ed.p.hwnd == h) {
            if self.exporting || self.quit || msg == WM_COMMAND && ed.drawing() {
                return Ok(());
            }
            match (msg, l as usize) {
                (WM_KEYDOWN, 27) if ed.cancel_drag() => {}
                (WM_CLOSE, _) | (WM_KEYDOWN, 27) => {
                    if confirm_discard(h, tr!(ConfirmDiscard)) {
                        self.editor = None
                    }
                }
                (WM_COMMAND, ui::CANCEL) => self.editor = None,
                (WM_DPICHANGED, _) => {
                    ed.p.monitor_changed()?;
                    ed.event(WM_SIZE, 0)?;
                }
                (WM_COMMAND, 209) => {
                    self.pin = Some(pin::Pin::show(&ed.shot)?);
                }
                (WM_COMMAND, ui::APPLY) => {
                    let shot = Arc::clone(&ed.shot);
                    let kind = ed.kind;
                    self.export(kind, Job::Edit, move || Ok(shot))?;
                    self.exporting = true;
                    ShowWindow(h, SW_HIDE);
                }
                _ => ed.event(msg, l)?,
            }
        } else if let Some(v) = self.view.as_mut().filter(|v| v.hwnd == h) {
            match msg {
                WM_CLOSE | WM_KILLFOCUS | WM_RBUTTONUP => self.view = None,
                WM_CAPTURECHANGED if v.start.is_some() => self.view = None,
                WM_KEYDOWN if l == 27 => self.view = None,
                WM_PAINT => v.paint(),
                WM_KEYDOWN if (37..=40).contains(&l) => v.nudge(l),
                WM_KEYDOWN if l == 13 && v.start.is_none() => {
                    if !v.window_mode(v.end) {
                        v.start = Some(v.end);
                        v.dragged = false;
                        v.paint();
                    } else if let Some(i) = v.hovered {
                        self.choose_window(i)?
                    }
                }
                WM_KEYDOWN if l == 32 && v.start.is_none() => {
                    if let Some(area) = v.previous {
                        let action = v.action;
                        if matches!(action, 4 | 5) {
                            self.view = None;
                            self.record(area, action == 5, None)?
                        } else {
                            let shot = v.shot.region(Area {
                                x: area.x - v.r.x,
                                y: area.y - v.r.y,
                                ..area
                            })?;
                            self.view = None;
                            if action == 8 {
                                self.editor = Some(editor::Editor::new(shot, "region")?)
                            } else {
                                self.after(shot, "region")?
                            }
                        }
                    }
                }
                WM_LBUTTONDOWN if v.action == 3 => {
                    v.start = Some(v.point(l));
                    SetCapture(h);
                }
                WM_LBUTTONUP if v.window_mode(v.point(l)) => {
                    ReleaseCapture();
                    let target = screen::hit(&v.windows, v.point(l));
                    let initial = v.start.take().and_then(|p| screen::hit(&v.windows, p));
                    if let Some(i) = target
                        && initial == target
                    {
                        self.choose_window(i)?
                    } else {
                        v.paint()
                    }
                }

                WM_LBUTTONDOWN => {
                    SetCapture(h);
                    v.end = v.point(l);
                    v.hovered = screen::hit(&v.windows, v.end);
                    v.dragged = false;
                    v.start = Some(v.end);
                    v.paint()
                }
                WM_MOUSEMOVE => v.drag(v.point(l)),
                WM_LBUTTONUP | WM_KEYDOWN
                    if msg == WM_LBUTTONUP || (l == 13 && !v.window_mode(v.end)) =>
                {
                    let end = if msg == WM_KEYDOWN { v.end } else { v.point(l) };
                    if msg == WM_KEYDOWN && v.start == Some(end) {
                        return Ok(());
                    }
                    if GetCapture() == h {
                        ReleaseCapture();
                    }
                    if let Some(a) = v.start.take() {
                        let r = Area::between(a, end);
                        if r.w > 0 && r.h > 0 {
                            let action = v.action;
                            let area = Area {
                                x: r.x + v.r.x,
                                y: r.y + v.r.y,
                                ..r
                            };
                            if matches!(action, 1 | 8 | 10) {
                                let s = v.shot.region(r)?;
                                if action != 10 {
                                    self.last_region = Some(area);
                                }
                                self.view = None;
                                if action == 10 {
                                    self.scroll = Some(scroll::Scroll::new(area, s)?);
                                    let key = self.c.bindings()?[0];
                                    tray(self.hwnd, NIM_MODIFY, Tray::Scrolling(tr!(ScrollTip)));
                                    MessageBoxW(
                                        self.hwnd,
                                        wide(&tr!(ScrollGuide, key)).as_ptr(),
                                        wide(tr!(ScrollTitle)).as_ptr(),
                                        MB_OK | MB_TOPMOST | dialog_flags(),
                                    );
                                } else if action == 8 {
                                    self.editor = Some(editor::Editor::new(s, "region")?)
                                } else {
                                    self.after(s, "region")?
                                }
                            } else {
                                self.view = None;
                                self.last_region = Some(area);
                                self.record(area, action == 5, None)?
                            }
                        } else {
                            v.paint()
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}
unsafe fn setup() -> Result<(), String> {
    TASKBAR.get_or_init(|| RegisterWindowMessageW(windows_sys::w!("TaskbarCreated")));
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let wc = WNDCLASSW {
        lpfnWndProc: Some(proc),
        hInstance: GetModuleHandleW(null_mut()),
        lpszClassName: CLASS,
        hIcon: LoadIconW(GetModuleHandleW(null_mut()), icon::APP),
        hbrBackground: GetStockObject(BLACK_BRUSH),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        ..Default::default()
    };
    if RegisterClassW(&wc) == 0 {
        return Err(last());
    }
    Ok(())
}
unsafe fn start() -> Result<(), String> {
    setup()?;
    if !FindWindowW(CLASS, windows_sys::w!("Glimvo")).is_null() {
        return Err(tr!(Running).into());
    }
    let hwnd = window("Glimvo", WS_POPUP, WS_EX_TOOLWINDOW, Area::default())?;
    let mut prefs = settings_path();
    if !prefs.exists() && prefs.with_file_name("snaprust.ini").is_file() {
        prefs.set_file_name("snaprust.ini")
    }
    let c = match Config::read(&prefs) {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Config::default(),
        Err(e) => {
            alert(&tr!(ReadFailed, e));
            Config {
                edit: true,
                ..Config::default()
            }
        }
    };
    i18n::select(&c.language);
    if !tray(hwnd, NIM_ADD, Tray::Idle) {
        return Err(tr!(TrayFailed).into());
    }
    let busy = hotkey::register(hwnd, &c)?;
    let (send, recv) = mpsc::channel();
    let mut app = App::new(hwnd, c, send);
    app.busy = busy;

    let mut m = MSG::default();
    loop {
        while let Ok(completion) = recv.try_recv() {
            app.jobs -= 1;
            let (job, res, preview) = match completion {
                Completion::Finished(job, res, preview) => (job, res, preview),
                Completion::Codecs => {
                    if let Some(settings) = &app.settings {
                        settings.refresh_codecs();
                    }
                    continue;
                }
                Completion::Review(shot) => {
                    app.reviewing = false;
                    if app.editor.is_some() {
                        alert(tr!(FinishFirst));
                    } else if !app.quit {
                        match editor::Editor::new(shot, "window") {
                            Ok(editor) => app.editor = Some(editor),
                            Err(err) => alert(&err),
                        }
                    }
                    continue;
                }
            };
            if job == Job::Window {
                app.reviewing = false;
            }
            if job == Job::Edit {
                app.finish_edit(res.is_ok())
            }
            if job == Job::Recording {
                KillTimer(hwnd, 2);
                app.recording = None;
                tray(hwnd, NIM_MODIFY, Tray::Idle);
            }
            if let Err(e) = res {
                alert(&e)
            } else if let Some(p) = preview
                && p.generation == app.generation
                && !app.quit
                && app.view.is_none()
                && app.recording.is_none()
                && app.scroll.is_none()
            {
                app.toast = toast::Toast::new(p).ok();
            }
        }
        if app.quit && app.jobs == 0 {
            break;
        }
        UPDATE_READY.set(app.ready_for_update());
        if GetMessageW(&mut m, null_mut(), 0, 0) <= 0 {
            break;
        }
        let result = match m.message {
            EVENT => app.event(m.hwnd, m.wParam as _, m.lParam),
            DONE => Ok(()),
            RESTORE_TRAY if m.hwnd == hwnd => {
                tray(
                    hwnd,
                    NIM_ADD,
                    if app.scroll.is_some() {
                        Tray::Scrolling(tr!(ScrollTip))
                    } else if let Some(rec) = &app.recording {
                        Tray::Recording(rec.started.elapsed().as_secs())
                    } else {
                        Tray::Idle
                    },
                );
                Ok(())
            }
            _ => {
                if app.record_key(&m)? {
                    continue;
                }
                let dialog = app
                    .settings
                    .as_ref()
                    .map(|p| p.hwnd)
                    .filter(|p| IsChild(*p, m.hwnd) != 0)
                    .or_else(|| {
                        app.editor
                            .as_ref()
                            .map(|e| e.p.hwnd)
                            .filter(|p| IsChild(*p, m.hwnd) != 0)
                    });
                if !app.exporting
                    && !app.quit
                    && let Some(ed) = &mut app.editor
                {
                    match ed.navigate(&m) {
                        Ok(true) => continue,
                        Err(e) => {
                            alert(&e);
                            continue;
                        }
                        Ok(false) => {}
                    }
                }
                if m.message == WM_KEYDOWN
                    && GetKeyState(VK_CONTROL as _) < 0
                    && let Some(ed) = &app.editor
                    && (ed.p.hwnd == m.hwnd || dialog == Some(ed.p.hwnd))
                    && (m.wParam == 83
                        || matches!(m.wParam, 89 | 90) && m.hwnd != GetDlgItem(ed.p.hwnd, 207))
                {
                    PostMessageW(
                        ed.p.hwnd,
                        WM_COMMAND,
                        match m.wParam {
                            83 => ui::APPLY,
                            89 => editor::REDO,
                            90 if GetKeyState(VK_SHIFT as _) < 0 => editor::REDO,
                            _ => editor::UNDO,
                        },
                        0,
                    );
                } else if let Some(d) = dialog
                    && m.message == WM_KEYDOWN
                    && m.wParam == 27
                {
                    PostMessageW(d, WM_CLOSE, 0, 0);
                } else if !dialog.is_some_and(|d| {
                    m.message == WM_KEYDOWN && m.wParam == 9 && IsDialogMessageW(d, &m) != 0
                }) {
                    TranslateMessage(&m);
                    DispatchMessageW(&m);
                } else if let Some(p) = &app.settings {
                    p.reveal_focus();
                }
                Ok(())
            }
        };
        if let Err(e) = result {
            alert(&e)
        }
    }
    tray(hwnd, NIM_DELETE, Tray::Remove);
    DestroyWindow(hwnd);
    Ok(())
}
#[cfg(test)]
mod native_tests;
fn main() {
    if let Err(e) = unsafe { start() } {
        alert(&e)
    }
}
