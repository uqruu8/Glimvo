use std::{thread::sleep, time::Duration};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
unsafe fn verify_icon(exe: &std::ffi::OsStr) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::{Foundation::FreeLibrary, System::LibraryLoader::*};
    let path: Vec<_> = exe.encode_wide().chain([0]).collect();
    unsafe {
        let module = LoadLibraryExW(
            path.as_ptr(),
            std::ptr::null_mut(),
            LOAD_LIBRARY_AS_DATAFILE,
        );
        assert!(!module.is_null());
        let resource = FindResourceW(module, 101 as _, RT_GROUP_ICON);
        assert!(!resource.is_null());
        let len = SizeofResource(module, resource);
        let ptr = LockResource(LoadResource(module, resource));
        assert!(!ptr.is_null());
        let bytes = std::slice::from_raw_parts(ptr.cast::<u8>(), len as usize);
        assert_eq!(&bytes[..6], &[0, 0, 1, 0, 9, 0]);
        let mut found = vec![];
        for entry in bytes[6..].as_chunks::<14>().0 {
            let size = if entry[0] == 0 {
                256
            } else {
                i32::from(entry[0])
            };
            found.push(size);
            let image = LoadImageW(module, 101 as _, IMAGE_ICON, size, size, LR_DEFAULTCOLOR);
            assert!(!image.is_null());
            DestroyIcon(image);
        }
        assert_eq!(found, [16, 20, 24, 32, 40, 48, 64, 128, 256]);
        FreeLibrary(module);
    }
}
use std::{os::windows::io::AsRawHandle, process::Child, time::Instant};
use windows_sys::Win32::{
    Foundation::{FILETIME, HWND, RECT},
    System::{
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX},
        Threading::{GR_GDIOBJECTS, GR_USEROBJECTS, GetGuiResources, GetProcessTimes},
    },
};

fn cpu_ms(child: &Child) -> f64 {
    let mut start = FILETIME::default();
    let mut end = start;
    let mut user = start;
    let mut kernel = start;
    assert_ne!(
        unsafe {
            GetProcessTimes(
                child.as_raw_handle(),
                &mut start,
                &mut end,
                &mut kernel,
                &mut user,
            )
        },
        0
    );
    let ticks = |t: FILETIME| (u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime);
    (ticks(user) + ticks(kernel)) as f64 / 10000.
}
fn resources(child: &Child) -> [u32; 2] {
    [GR_GDIOBJECTS, GR_USEROBJECTS]
        .map(|kind| unsafe { GetGuiResources(child.as_raw_handle(), kind) })
}
fn sample(child: &Child, phase: &str, start: Instant, base: f64) {
    let elapsed = start.elapsed().as_secs_f64();
    let cpu = cpu_ms(child) - base;
    let mut m = PROCESS_MEMORY_COUNTERS_EX {
        cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        ..Default::default()
    };
    assert_ne!(
        unsafe { K32GetProcessMemoryInfo(child.as_raw_handle(), (&raw mut m).cast(), m.cb) },
        0
    );
    println!(
        "{phase}: {elapsed:.3}s CPU {cpu:.2}ms WS {} private {} peak {} GDI/USER {:?}",
        m.WorkingSetSize,
        m.PrivateUsage,
        m.PeakWorkingSetSize,
        resources(child)
    );
}

unsafe fn profile_overlay(child: &Child, owner: HWND, class: *const u16, command: usize) -> bool {
    unsafe {
        let start = Instant::now();
        PostMessageW(owner, WM_HOTKEY, command, 0);
        let view = loop {
            let mut h = std::ptr::null_mut();
            let mut found = None;
            loop {
                h = FindWindowExW(std::ptr::null_mut(), h, class, std::ptr::null());
                if h.is_null() {
                    break;
                }
                let mut id = 0;
                GetWindowThreadProcessId(h, &mut id);
                if h != owner && id == child.id() && IsWindowVisible(h) != 0 {
                    found = Some(h);
                    break;
                }
            }
            if let Some(h) = found {
                break h;
            }
            if start.elapsed() > Duration::from_secs(4) {
                PostMessageW(owner, WM_CLOSE, 0, 0);
                return false;
            }
            sleep(Duration::from_millis(4));
        };
        let mut r = RECT::default();
        GetClientRect(view, &mut r);
        println!(
            "selector {command} {} x {} visible {:?}",
            r.right,
            r.bottom,
            start.elapsed()
        );
        sleep(Duration::from_millis(100));
        let base = cpu_ms(child);
        let active = Instant::now();
        for i in 0..180 {
            let i = i % 60;
            let x = r.right / 4 + i * r.right / 120;
            let y = r.bottom / 3 + i * r.bottom / 240;
            PostMessageW(view, WM_MOUSEMOVE, 0, ((y << 16) | x) as _);
            sleep(Duration::from_millis(16));
        }
        sample(child, "active", active, base);
        PostMessageW(view, WM_KEYDOWN, 27, 0);
        let start = Instant::now();
        let base = cpu_ms(child);
        sleep(Duration::from_millis(700));
        sample(child, "after", start, base);
        IsWindow(view) == 0
    }
}
#[test]
#[ignore = "run explicitly with GLIMVO_SMOKE_EXE set to a built binary"]
fn tray_lifecycle() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    let availability = || unsafe {
        [
            (0, 44),
            (MOD_SHIFT, 44),
            (MOD_CONTROL, 44),
            (MOD_CONTROL | MOD_SHIFT, 82),
            (MOD_CONTROL | MOD_SHIFT, 71),
        ]
        .map(|(mods, key)| {
            let hwnd = std::ptr::null_mut();
            let free = RegisterHotKey(hwnd, 77, mods | MOD_NOREPEAT, key) != 0;
            if free {
                UnregisterHotKey(hwnd, 77);
            }
            free
        })
    };
    let before = availability();
    println!("Default shortcuts available at launch {before:?}");
    let exe = std::env::var_os("GLIMVO_SMOKE_EXE").unwrap();
    let class = windows_sys::w!("Glimvo.Desktop.1");
    let title = windows_sys::w!("Glimvo");
    unsafe {
        assert!(
            FindWindowW(class, title).is_null(),
            "Exit the running Glimvo instance first"
        );
        verify_icon(&exe);
    }
    let start = std::time::Instant::now();
    let mut child = std::process::Command::new(exe).spawn().unwrap();
    unsafe {
        let hwnd = loop {
            let hwnd = FindWindowW(class, title);
            let mut id = 0;
            GetWindowThreadProcessId(hwnd, &mut id);
            if id == child.id() {
                break hwnd;
            }
            assert!(
                start.elapsed() < Duration::from_secs(8),
                "tray window not found"
            );
            sleep(Duration::from_millis(10));
        };
        println!("Hidden window creation {:?}", start.elapsed());
        sleep(Duration::from_millis(900));
        assert!(child.try_wait().unwrap().is_none());
        let during = availability();
        println!("Default shortcuts available while running {during:?}");
        let cpu = cpu_ms(&child);
        let since = std::time::Instant::now();
        sleep(Duration::from_secs(5));
        sample(&child, "idle", since, cpu);
        if std::env::var_os("GLIMVO_PROFILE").is_some() {
            for command in [1, 4, 5] {
                assert!(profile_overlay(&child, hwnd, class, command));
            }
            let after = Instant::now();
            let base = cpu_ms(&child);
            sleep(Duration::from_secs(3));
            sample(&child, "warm idle", after, base);
        }
        let mut owner = 0;
        GetWindowThreadProcessId(hwnd, &mut owner);
        assert_eq!(owner, child.id(), "Tray closed during measurement");
        assert_ne!(PostMessageW(hwnd, WM_CLOSE, 0, 0), 0);
        for _ in 0..100 {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success());
                assert_eq!(before, availability());
                return;
            }
            sleep(Duration::from_millis(30));
        }
        panic!("Tray failed to close. Check for a shortcut warning.");
    }
}
