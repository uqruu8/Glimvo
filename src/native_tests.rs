use super::*;

#[test]
#[ignore = "measures process-wide resources with other tests stopped"]
fn editor_resource_cycles() {
    use windows_sys::Win32::System::Threading::*;
    unsafe {
        if GetClassInfoW(
            GetModuleHandleW(null_mut()),
            CLASS,
            &mut WNDCLASSW::default(),
        ) == 0
        {
            setup().unwrap();
        }
        let counts = || {
            [GR_GDIOBJECTS, GR_USEROBJECTS].map(|kind| GetGuiResources(GetCurrentProcess(), kind))
        };
        // Service deferred window cleanup as the app's message loop would.
        let settle = || {
            let mut msg = MSG::default();
            let until = std::time::Instant::now() + std::time::Duration::from_millis(400);
            loop {
                while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&msg);
                }
                let remaining = until.saturating_duration_since(std::time::Instant::now());
                if remaining.is_zero() {
                    break;
                }
                MsgWaitForMultipleObjects(
                    0,
                    null_mut(),
                    0,
                    remaining.as_millis() as u32 + 1,
                    QS_ALLINPUT,
                );
            }
            GdiFlush();
            counts()
        };
        let after_close = |editor: editor::Editor| {
            let hwnd = editor.p.hwnd;
            drop(editor);
            GdiFlush();
            assert_eq!(IsWindow(hwnd), 0);
            settle()
        };
        let cycle = || {
            let shot = Shot {
                redacted: false,
                w: 100,
                h: 100,
                data: [4, 18, 95, 0].repeat(10000),
            };
            let mut editor = editor::Editor::new(shot, "window").unwrap();
            let hwnd = editor.p.hwnd;
            SetWindowPos(
                hwnd,
                HWND_BOTTOM,
                -16000,
                -16000,
                820,
                480,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            editor.event(WM_SIZE, 0).unwrap();
            assert_eq!(SendMessageW(hwnd, WM_ERASEBKGND, 0, 0), 1);
            editor.check_frames();
            assert_ne!(GetCapture(), hwnd);
            SetFocus(null_mut());
            UpdateWindow(hwnd);
            let open = settle();
            (open, after_close(editor))
        };
        cycle();
        let initial = cycle();
        let samples = std::array::from_fn::<_, 12, _>(|_| cycle());
        println!("GDI/USER open and closed over 12 cycles: {initial:?}");
        let original = Arc::new(Shot {
            redacted: false,
            w: 3840,
            h: 2160,
            data: [4, 18, 95, 0].repeat(3840 * 2160),
        });
        let cycle_4k = || {
            let mut editor = editor::Editor::shared(Arc::clone(&original), "window").unwrap();
            let start = std::time::Instant::now();
            editor.annotate_sample();
            println!("4K two markers and one arrow: {:?}", start.elapsed());
            let marked = Arc::clone(&editor.shot);
            assert!(marked.data != original.data);
            for _ in 0..3 {
                editor.event(WM_COMMAND, editor::UNDO as _).unwrap();
            }
            assert!(editor.shot.data == original.data);
            for _ in 0..3 {
                editor.event(WM_COMMAND, editor::REDO as _).unwrap();
            }
            assert!(editor.shot.data == marked.data);
            after_close(editor)
        };
        let closed = cycle_4k();
        assert_eq!(samples, [initial; 12]);
        assert_eq!(closed, initial.1);
        assert_eq!(cycle_4k(), closed);
        println!("GDI/USER after each 4K cycle: {closed:?}");
    }
}

#[test]
#[ignore = "briefly overlaps two test windows on an interactive desktop"]
fn covered_window_surface() {
    use windows_sys::Win32::{
        Graphics::Dwm::DwmFlush,
        System::{
            SystemServices::{SS_BITMAP, SS_BLACKRECT},
            Threading::*,
        },
    };
    struct Popup(HWND);
    impl Drop for Popup {
        fn drop(&mut self) {
            unsafe {
                DestroyWindow(self.0);
            }
        }
    }
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let popup = |name: &str, left, style| {
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
                windows_sys::w!("STATIC"),
                wide(name).as_ptr(),
                WS_POPUP | style,
                left,
                84,
                160,
                96,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null_mut()),
                null_mut(),
            );
            assert!(!hwnd.is_null());
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE,
            );
            UpdateWindow(hwnd);
            DwmFlush();
            Popup(hwnd)
        };
        let name = format!("Glimvo covered {}", std::process::id());
        let target = popup(&name, 80, SS_BITMAP);
        let pattern: Vec<_> = (0..96u8)
            .flat_map(|y| (0..160u8).map(move |x| [x, y, x ^ y, 0]))
            .collect();
        let bitmap = CreateBitmap(160, 96, 1, 32, pattern.as_ptr().cast());
        assert!(!bitmap.is_null());
        SendMessageW(target.0, STM_SETIMAGE, IMAGE_BITMAP as _, bitmap as _);
        UpdateWindow(target.0);
        DwmFlush();
        let window = screen::targets(screen::desktop())
            .into_iter()
            .find(|t| t.title == name)
            .unwrap()
            .window;
        let area = window.bounds(screen::desktop()).unwrap();
        let clean = screen::Surface::new(area.w, area.h).unwrap();
        let dc = GetDC(target.0);
        assert_ne!(BitBlt(clean.dc, 0, 0, area.w, area.h, dc, 0, 0, SRCCOPY), 0);
        ReleaseDC(target.0, dc);
        GdiFlush();
        assert_ne!(clean.bytes()[..3], clean.bytes()[400..403]);
        let cover_name = format!("Glimvo cover {}", std::process::id());
        let _cover = popup(&cover_name, 160, SS_BLACKRECT);
        let items: Vec<_> = screen::targets(screen::desktop())
            .into_iter()
            .filter(|item| item.title == name || item.title == cover_name)
            .collect();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].title, cover_name);
        let overlap = items[0].area.clip(items[1].area).unwrap();
        let covered = overlap.w * overlap.h;
        assert_eq!(covered, 80 * 96);
        let visible = screen::grab(area).unwrap();
        let differences = |data: &[u8]| {
            assert_eq!(data.len(), clean.bytes().len());
            clean
                .bytes()
                .as_chunks::<4>()
                .0
                .iter()
                .zip(data.as_chunks::<4>().0)
                .filter(|(a, b)| a[..3] != b[..3])
                .count()
        };
        assert!(differences(&visible.data) >= covered as usize);
        let storage = visible.data.as_ptr();
        let worker = std::thread::spawn(move || window.snapshot(visible));
        let start = std::time::Instant::now();
        let mut message = MSG::default();
        while !worker.is_finished() {
            assert!(start.elapsed().as_secs() < 5);
            PeekMessageW(&mut message, null_mut(), 0, 0, PM_NOREMOVE);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let image = worker.join().unwrap().ok().unwrap();
        assert_eq!(image.data.as_ptr(), storage);
        assert_eq!(differences(&image.data), 0);
        let handles = || GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS);
        let before = handles();
        {
            let mut capture = screen::WindowCapture::default();
            let mut frame = screen::Surface::new(area.w, area.h).unwrap();
            for _ in 0..16 {
                assert_eq!(capture.grab(window, &mut frame).unwrap(), area);
                assert_eq!(differences(frame.bytes()), 0);
            }
        }
        assert_eq!(before, handles());
        assert_ne!(IsWindowVisible(target.0), 0);
        let black = vec![0u8; image.data.len()];
        let bytes = SetBitmapBits(bitmap, black.len() as _, black.as_ptr().cast());
        assert_eq!(bytes as usize, black.len());
        InvalidateRect(target.0, null_mut(), 0);
        UpdateWindow(target.0);
        DwmFlush();
        let mut marker = image;
        marker.data[0] ^= 255;
        let fallback = window.snapshot(marker).err().unwrap();
        assert_eq!(differences(&fallback.data), 1);
        let old = SendMessageW(target.0, STM_SETIMAGE, IMAGE_BITMAP as _, 0) as HBITMAP;
        if !old.is_null() && old != bitmap {
            DeleteObject(old);
        }
        DeleteObject(bitmap);
        println!(
            "{covered} covered pixels restored, 16 clean recording frames, blank fallback OK, {before} GDI objects before and after"
        );
    }
}

#[test]
#[ignore = "samples desktop pixels in memory only"]
fn live_desktop_surface() {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let desk = screen::desktop();
    let mut surface = screen::Surface::new(desk.w, desk.h).unwrap();
    surface.grab(desk).unwrap();
    assert_eq!(surface.bytes().len(), (desk.w * desk.h * 4) as usize);
    let mut small = screen::Surface::new(320, 180).unwrap();
    small.grab(desk).unwrap();
    small.pointer(desk);
    assert_eq!(small.bytes().len(), 320 * 180 * 4);
    let handles = || unsafe {
        use windows_sys::Win32::System::Threading::*;
        GetGuiResources(GetCurrentProcess(), GR_GDIOBJECTS)
    };
    let initial = handles();
    let mut times = [std::time::Duration::ZERO; 5];
    for sample in &mut times {
        let start = std::time::Instant::now();
        for _ in 0..500 {
            small.pointer(desk);
        }
        *sample = start.elapsed();
    }
    times.sort_unstable();
    println!("500 cursor draws, median {:?}", times[2]);
    for _ in 0..64 {
        let mut frame = screen::Surface::new(80, 45).unwrap();
        frame.grab(desk).unwrap();
        frame.pointer(desk);
    }
    let count = handles();
    println!("GDI objects before and after 64 capture cycles: {initial} / {count}");
    assert_eq!(initial, count);
}

#[test]
#[ignore = "moves a temporary blank window on the desktop"]
fn tracked_recording_window() {
    unsafe {
        use windows_sys::Win32::Graphics::Dwm::DwmFlush;
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let desk = screen::desktop();
        let title = format!("Glimvo target {}", std::process::id());
        let handle = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            windows_sys::w!("STATIC"),
            wide(&title).as_ptr(),
            WS_POPUP,
            40,
            40,
            120,
            80,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null_mut()),
            null_mut(),
        );
        assert!(!handle.is_null());
        let position = |x, y, w, h| {
            assert_ne!(
                SetWindowPos(
                    handle,
                    HWND_BOTTOM,
                    x,
                    y,
                    w,
                    h,
                    SWP_SHOWWINDOW | SWP_NOACTIVATE
                ),
                0
            );
            DwmFlush();
        };
        position(40, 40, 120, 80);
        let window = screen::targets(desk)
            .into_iter()
            .find(|t| t.title == title)
            .unwrap()
            .window;
        let a = window.bounds(desk).unwrap();
        position(72, 64, 120, 80);
        let b = window.bounds(desk).unwrap();
        assert_eq!((b.x - a.x, b.y - a.y), (32, 24));
        position(72, 64, 60, 80);
        let small = window.bounds(desk).unwrap();
        assert!(small.w < b.w);
        let mut output = screen::Surface::new(120, 80).unwrap();
        output
            .load(&Shot {
                redacted: false,
                w: 120,
                h: 80,
                data: vec![255; 120 * 80 * 4],
            })
            .unwrap();
        output.grab(small).unwrap();
        assert!(
            output
                .bytes()
                .as_chunks::<480>()
                .0
                .iter()
                .all(|row| row[..3] == [0, 0, 0] && row[476..479] == [0, 0, 0])
        );
        ShowWindow(handle, SW_SHOWMINNOACTIVE);
        assert!(window.bounds(desk).is_none());
        ShowWindow(handle, SW_SHOWNOACTIVATE);
        ShowWindow(handle, SW_HIDE);
        assert!(window.bounds(desk).is_none());
        DestroyWindow(handle);
        assert!(window.bounds(desk).is_none());
    }
}

unsafe fn preview(panel: &ui::Panel, tag: &str) {
    if std::env::var_os("GLIMVO_PREVIEWS").is_none() {
        return;
    }
    SetWindowPos(
        panel.hwnd,
        HWND_BOTTOM,
        -16000,
        -16000,
        0,
        0,
        SWP_NOACTIVATE | SWP_NOSIZE | SWP_SHOWWINDOW,
    );
    UpdateWindow(panel.hwnd);
    let mut window = RECT::default();
    let mut client = RECT::default();
    let mut origin = POINT::default();
    assert_ne!(GetWindowRect(panel.hwnd, &mut window), 0);
    assert_ne!(GetClientRect(panel.hwnd, &mut client), 0);
    assert_ne!(ClientToScreen(panel.hwnd, &mut origin), 0);
    let surface =
        screen::Surface::new(window.right - window.left, window.bottom - window.top).unwrap();
    SendMessageW(
        panel.hwnd,
        WM_PRINT,
        surface.dc as _,
        (PRF_CLIENT | PRF_CHILDREN | PRF_ERASEBKGND | PRF_NONCLIENT) as _,
    );
    GdiFlush();
    ShowWindow(panel.hwnd, SW_HIDE);
    std::fs::create_dir_all("tmp").unwrap();
    let file = std::fs::File::create_new(format!("tmp/{tag}-{}.png", std::process::id())).unwrap();
    let shot = surface
        .region(Area {
            x: origin.x - window.left,
            y: origin.y - window.top,
            w: client.right,
            h: client.bottom,
        })
        .unwrap();
    shot.png(file).unwrap();
    if matches!(tag, "ui-ar-Light" | "ui-en-Light") {
        let code = i18n::current().code;
        let mut ed = editor::Editor::new(shot, "preview").unwrap();
        ed.annotate_sample();
        preview(&ed.p, &format!("workspace-{code}"));
        ed.check_controls();
        preview(&ed.p, &format!("pixel-{code}"));
        for (w, h, kind) in [(600, 640, "narrow"), (820, 420, "short")] {
            SetWindowPos(ed.p.hwnd, HWND_BOTTOM, -16000, -16000, w, h, SWP_NOACTIVATE);
            ed.event(WM_SIZE, 0).unwrap();
            ed.check_controls();
            preview(&ed.p, &format!("workspace-{code}-{kind}"));
        }
    }
}
unsafe fn preview_pages(p: &settings::Settings, code: &str) {
    use settings::Page;
    for page in Page::ALL {
        p.switch(page);
        assert_eq!(p.page(), page);
        preview(p, &format!("ui-{code}-{page:?}"));
    }
    p.switch(Page::Appearance);
    p.appearance(settings::MODE + 1);
    p.appearance(settings::COLOR + 2);
    preview(p, &format!("ui-{code}-Light"));
    p.appearance(settings::RESET_LOOK);
    p.switch(Page::General);
    verify_scrolling(p, code);
}

unsafe fn verify_scrolling(p: &settings::Settings, code: &str) {
    let rect = |h| {
        let mut r = RECT::default();
        GetWindowRect(h, &mut r);
        r
    };
    let height = |r: RECT| r.bottom - r.top;
    let resize = |h| {
        SetWindowPos(
            p.hwnd,
            null_mut(),
            0,
            0,
            rect(p.hwnd).right - rect(p.hwnd).left,
            h,
            SWP_NOMOVE | SWP_NOACTIVATE | SWP_NOZORDER,
        );
    };
    let full = height(rect(p.hwnd));
    resize(full - p.scale);
    preview(p, &format!("ui-{code}-Short"));
    let body = GetParent(p.item(11));
    let clip = GetParent(body);
    let cut = rect(body).bottom - rect(clip).bottom;
    assert!(cut > 0);
    let top = rect(p.item(11)).top;
    let button = rect(p.item(ui::APPLY)).top;
    let tab = rect(p.item(settings::NAV)).top;
    let wheel = |delta: i16| {
        SendMessageW(p.hwnd, WM_MOUSEWHEEL, (delta as u16 as usize) << 16, 0);
    };
    let mut msg = MSG::default();
    let timer = |msg: &mut MSG| PeekMessageW(msg, p.hwnd, WM_TIMER, WM_TIMER, PM_REMOVE) != 0;
    wheel(-360);
    let start = std::time::Instant::now();
    let mut steps = 0;
    while rect(p.item(11)).top > top - cut {
        assert!(start.elapsed().as_secs() < 3, "scroll stalled");
        if timer(&mut msg) {
            DispatchMessageW(&msg);
            steps += 1;
        } else {
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
    }
    assert!(steps > 1);
    assert_eq!(rect(p.item(11)).top, top - cut);
    assert_eq!(rect(p.item(ui::APPLY)).top, button);
    assert_eq!(rect(p.item(settings::NAV)).top, tab);
    std::thread::sleep(std::time::Duration::from_millis(45));
    assert!(!timer(&mut msg));
    preview(p, &format!("ui-{code}-Scrolled"));
    let x = if i18n::rtl() { 14 } else { ui::SETTINGS_W - 14 } * p.scale / 96;
    let mut point = POINT {
        x: 0,
        y: rect(clip).bottom - 5,
    };
    ScreenToClient(p.hwnd, &mut point);
    SendMessageW(p.hwnd, WM_LBUTTONDOWN, 0, ((point.y << 16) | x) as _);
    SendMessageW(p.hwnd, WM_MOUSEMOVE, 0, x as _);
    SendMessageW(p.hwnd, WM_LBUTTONUP, 0, x as _);
    assert_eq!(rect(p.item(11)).top, top);
    let page = MSG {
        hwnd: p.hwnd,
        message: WM_KEYDOWN,
        wParam: VK_NEXT as _,
        ..Default::default()
    };
    assert!(p.navigate(&page));
    p.switch(settings::Page::Appearance);
    wheel(-120);
    std::thread::sleep(std::time::Duration::from_millis(45));
    assert!(!timer(&mut msg));
    p.switch(settings::Page::General);
    resize(full);
    assert_eq!(height(rect(p.hwnd)), full);
}
#[test]
fn native_controls_and_dib() {
    unsafe {
        setup().unwrap();
        let config = Config {
            dir: r"C:\Pictures\Glimvo".into(),
            ..Config::default()
        };
        let mut panel = settings::Settings::new(&config).unwrap();
        for dpi in [96, 144, 120, 96] {
            panel.rescale(dpi).unwrap();
            let mut r = RECT::default();
            GetWindowRect(panel.item(11), &mut r);
            assert_eq!(r.right - r.left, ui::scaled([258, 228, 470, 21], dpi)[2]);
            assert_eq!(panel.read().unwrap(), config);
        }
        panel.monitor_changed().unwrap();
        preview_pages(&panel, "en");
        panel.switch(settings::Page::Shortcuts);
        panel.display_keys(5);
        assert!(panel.text(50).starts_with('!'));
        assert_eq!(panel.text(51), "Shift+PrtScr");
        preview(&panel, "conflicts");
        panel.display_keys(0);
        panel.switch(settings::Page::General);
        panel.insert("_{date}");
        assert_eq!(panel.text(12), format!("{}_{{date}}", config.pattern));
        assert!(panel.text(43).ends_with(".png"));
        panel.set(12, &config.pattern);
        panel.refresh_preview();
        i18n::select("ar");
        let arabic = Config {
            language: "ar".into(),
            ..config.clone()
        };
        let mut ar = settings::Settings::new(&arabic).unwrap();
        assert_eq!(ar.read().unwrap(), arabic);
        preview_pages(&ar, "ar");
        for dpi in [96, 120, 144, 192] {
            for p in [&mut ar, &mut panel] {
                p.rescale(dpi).unwrap();
                let dc = GetDC(p.hwnd);
                let font = SendMessageW(p.item(11), WM_GETFONT, 0, 0);
                let prev = SelectObject(dc, font as _);
                for (id, padding) in settings::Page::ALL
                    .into_iter()
                    .map(|page| (page.tab(), 60))
                    .chain((20..=25).map(|id| (id, 90)))
                    .chain([(ui::APPLY, 0), (ui::CANCEL, 0)])
                {
                    let label = p.text(id as i32);
                    assert!(!label.is_empty());
                    let mut bounds = RECT::default();
                    assert_ne!(GetClientRect(p.item(id), &mut bounds), 0);
                    let mut text = RECT::default();
                    DrawTextW(
                        dc,
                        wide(&label).as_ptr(),
                        -1,
                        &mut text,
                        DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
                    );
                    assert!(
                        text.right > 0
                            && text.right + padding * dpi / 96 <= bounds.right
                            && text.bottom <= bounds.bottom,
                        "Clipped at {dpi} DPI: {label}"
                    );
                }
                SelectObject(dc, prev);
                ReleaseDC(p.hwnd, dc);
            }
        }
        ar.rescale(96).unwrap();
        assert_eq!(ar.text(ui::APPLY as _), "تطبيق");
        assert_ne!(
            GetWindowLongW(GetDlgItem(ar.hwnd, 101), GWL_EXSTYLE) as u32 & WS_EX_RTLREADING,
            0
        );
        assert_eq!(
            GetWindowLongW(ar.item(11), GWL_EXSTYLE) as u32 & WS_EX_RTLREADING,
            0
        );
        let dc = GetDC(ar.hwnd);
        let font = SendMessageW(GetDlgItem(ar.hwnd, 101), WM_GETFONT, 0, 0);
        let prev = SelectObject(dc, font as _);
        let label = wide("تطبيق اللغة العربية");
        let mut glyphs = vec![0u16; label.len() - 1];
        let n = GetGlyphIndicesW(
            dc,
            label.as_ptr(),
            glyphs.len() as i32,
            glyphs.as_mut_ptr(),
            GGI_MARK_NONEXISTING_GLYPHS,
        );
        assert_eq!(n as usize, glyphs.len());
        assert!(!glyphs.contains(&0xffff));
        SelectObject(dc, prev);
        ReleaseDC(ar.hwnd, dc);
        assert!(theme::selected(ar.item(settings::LANG + 1)));
        assert_eq!(ar.read().unwrap().language, "ar");

        assert_eq!(panel.read().unwrap(), config);
        let shot = Shot {
            redacted: false,
            w: 100,
            h: 100,
            data: [4, 18, 95, 0].repeat(10000),
        };
        let mut surface = screen::Surface::new(100, 100).unwrap();
        surface.load(&shot).unwrap();
        assert_eq!(
            surface
                .region(Area::between((10, 2), (30, 30)))
                .unwrap()
                .data
                .len(),
            2240
        );
        let mut ed = editor::Editor::new(shot, "test").unwrap();
        if std::env::var_os("GLIMVO_PREVIEWS").is_some() {
            preview(&ed.p, "editor-ar");
            i18n::select("en");
            ed.translate(false).unwrap();
            preview(&ed.p, "editor-en");
            i18n::select("ar");
            ed.translate(false).unwrap();
        }
        ed.check_frames();
        ed.check_steps();
        ed.exercise();
        preview(&ed.p, "editor");
        let pin = pin::Pin::show(&ed.shot).unwrap();
        pin.paint();
        assert_eq!(Arc::strong_count(&ed.shot), 2);
        verify_export_retry(ed);
        verify_interactions();
        let hidden = window(
            "Region test",
            WS_POPUP,
            WS_EX_TOOLWINDOW,
            Area {
                x: 0,
                y: 0,
                w: 100,
                h: 100,
            },
        )
        .unwrap();
        let taskbar = *TASKBAR.get().unwrap();
        assert_ne!(taskbar, 0);
        SendMessageW(hidden, taskbar, 0, 0);
        let mut restore = MSG::default();
        assert_ne!(
            PeekMessageW(&mut restore, hidden, RESTORE_TRAY, RESTORE_TRAY, PM_REMOVE),
            0
        );
        let r = Area::between((-100, -10), (0, 90));
        let mut view = View::for_test(hidden, r, surface);
        view.start = Some((85, 90));
        view.end = (85, 90);
        for end in [(1, 99), (99, 1), (85, 45), (5, 90), (99, 99)] {
            view.drag(end);
            assert_eq!(view.end, end);
            assert_eq!(view.start, Some((85, 90)));
            assert!(view.hud.right > view.hud.left && view.hud.bottom > view.hud.top);
        }
        view.drag((10, 15));
        assert_eq!(view.point(0x0040ffff), (0, 64));
        assert_eq!(
            view.shot
                .region(Area::between((85, 90), view.end))
                .unwrap()
                .data
                .len(),
            75 * 75 * 4
        );
        view.action = 3;
        view.start = None;
        view.windows = vec![screen::Target {
            area: Area {
                x: 1,
                y: 4,
                w: 48,
                h: 24,
            },
            title: "Synthetic".into(),
            window: Default::default(),
        }];
        let (send, _) = mpsc::channel();
        let mut app = App::new(null_mut(), Config::default(), send);
        let handle = view.hwnd;
        app.view = Some(view);
        let point = (14 << 16) | 8;
        app.event(handle, WM_MOUSEMOVE, point).unwrap();
        assert_eq!(app.view.as_ref().unwrap().hovered, Some(0));
        app.event(handle, WM_LBUTTONDOWN, point).unwrap();
        app.event(handle, WM_LBUTTONUP, point).unwrap();
        let shot = &app.editor.as_ref().unwrap().shot;
        assert_eq!((shot.w, shot.h), (48, 24));
        assert_eq!(shot.data, [4, 18, 95, 0].repeat(48 * 24));
        for (key, action, size) in [(13, 3, (48, 24)), (32, 8, (20, 16)), (13, 8, (31, 25))] {
            app.editor = None;
            let r = Area::between((-100, -10), (0, 90));
            let hwnd = window("Keys", WS_POPUP, WS_EX_TOOLWINDOW, r).unwrap();
            let mut shot = screen::Surface::new(r.w, r.h).unwrap();
            shot.load(&Shot {
                redacted: false,
                w: r.w,
                h: r.h,
                data: [35, 11, 0, 0].repeat(10000),
            })
            .unwrap();
            let mut view = View::for_test(hwnd, r, shot);
            view.start = Some((10, 10));
            view.end = (11, 12);
            view.action = 4;
            view.windows.push(screen::Target {
                area: Area::between((2, 4), (50, 28)),
                title: "Synthetic".into(),
                window: Default::default(),
            });
            view.hovered = Some(0);
            view.previous = Some(Area::between((-75, 0), (-55, 16)));
            for action in [4, 5] {
                view.action = action;
                view.dragged = false;
                assert!(view.window_mode((11, 12)));
                assert!(!view.window_mode((21, 20)));
                view.drag((40, 45));
                view.drag((11, 12));
                assert!(!view.window_mode(view.end));
                view.start = None;
                view.paint();
                view.start = Some((10, 10));
            }
            view.action = action;
            view.start = None;
            app.view = Some(view);
            if action == 8 && key == 13 {
                app.event(hwnd, WM_KEYDOWN, 13).unwrap();
                let view = app.view.as_mut().unwrap();
                assert_eq!(view.start, Some((11, 12)));
                view.drag((42, 37));
            }
            app.event(hwnd, WM_KEYDOWN, key).unwrap();
            assert!(app.view.is_none());
            let s = &app.editor.as_ref().unwrap().shot;
            assert_eq!((s.w, s.h), size);
            assert!(
                s.data
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|p| *p == [35, 11, 0, 0])
            );
        }
        for rec in [false, true] {
            let h = icon::make(rec);
            assert!(!h.is_null());
            DestroyIcon(h);
        }
    }
}

#[test]
fn preference_file_round_trip() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tmp");
    std::fs::create_dir_all(&dir).unwrap();
    let id = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = dir.join(format!("round-trip-{id}.ini"));
    let mut c = Config {
        dir: r"C:\Pictures\Glimvo".into(),
        ..Config::default()
    };
    c.write(&path).unwrap();
    c.pattern = "لقطة".into();
    c.write(&path).unwrap();
    assert_eq!(Config::read(&path).unwrap(), c);
    let original = std::fs::read(&path).unwrap();
    let invalid = Config {
        pattern: "bad\nline".into(),
        ..c.clone()
    };
    assert!(invalid.write(&path).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), original);
    let link = dir.join(format!("linked-{id}.ini"));
    if std::fs::hard_link(&path, &link).is_ok() {
        assert!(Config::read(&link).is_err());
        assert!(Config::default().write(&link).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), original);
    }
}
#[test]
fn update_command_is_in_the_tray_menu() {
    let (send, _) = mpsc::channel();
    let app = App::new(null_mut(), Config::default(), send);
    unsafe {
        let menu = app.tray_menu().unwrap();
        let mut label = [0; 64];
        let len = GetMenuStringW(
            menu,
            CHECK_UPDATES as _,
            label.as_mut_ptr(),
            64,
            MF_BYCOMMAND,
        );
        DestroyMenu(menu);
        assert_eq!(
            String::from_utf16_lossy(&label[..len as usize]),
            tr!(CheckUpdates)
        );
    }
}

#[test]
fn open_captures_during_scroll_keeps_the_session() {
    let (send, _) = mpsc::channel();
    let config = Config {
        dir: Default::default(),
        ..Default::default()
    };
    let mut app = App::new(null_mut(), config, send);
    let area = Area::between((0, 0), (20, 80));
    let shot = Shot {
        redacted: false,
        w: area.w,
        h: area.h,
        data: vec![0; 20 * 80 * 4],
    };
    assert!(app.ready_for_update());
    app.scroll = Some(scroll::Scroll::new(area, shot).unwrap());
    assert!(!app.ready_for_update());
    assert_eq!(unsafe { app.run(6) }, Err(tr!(FolderPath).into()));
    assert_eq!(app.scroll.unwrap().parts, 1);
}

#[test]
fn display_changes_and_suspend_request_a_clean_recording_stop() {
    let (send, _) = mpsc::channel();
    let mut app = App::new(null_mut(), Config::default(), send);
    let (stop, receiver) = mpsc::channel();
    app.recording = Some(Recording {
        stop,
        started: std::time::Instant::now(),
        format: "MP4",
    });
    for msg in [WM_DISPLAYCHANGE, WM_POWERBROADCAST] {
        unsafe { app.event(null_mut(), msg, 0).unwrap() };
        assert_eq!(receiver.try_recv(), Ok(()));
        assert!(app.recording.is_some());
        assert!(!app.ready_for_update());
    }
}

#[test]
fn installer_shutdown_waits_for_work() {
    let (send, _) = mpsc::channel();
    let mut app = App::new(null_mut(), Config::default(), send);
    for jobs in [0, 1, 0] {
        app.jobs = jobs;
        UPDATE_READY.set(app.ready_for_update());
        let allowed = unsafe { proc(null_mut(), WM_QUERYENDSESSION, 0, ENDSESSION_CLOSEAPP as _) };
        assert_eq!(allowed != 0, jobs == 0);
    }
}

#[test]
fn window_fallback_requires_review_before_export() {
    let (send, recv) = mpsc::channel();
    let mut app = App::new(null_mut(), Config::default(), send);
    app.export("window", Job::Window, || {
        Err(Shot {
            redacted: false,
            w: 1,
            h: 1,
            data: vec![1, 2, 3, 0],
        })
    })
    .unwrap();
    assert!(matches!(
        recv.recv_timeout(std::time::Duration::from_secs(5)),
        Ok(Completion::Review(_))
    ));
}

#[test]
fn collision_safe_files() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tmp")
        .join(format!("names-{}", std::process::id()));
    let c = Config {
        dir,
        pattern: "same".into(),
        ..Default::default()
    };
    let (mut file, first) = c.create("region", "png").unwrap();
    std::io::Write::write_all(&mut file, b"first").unwrap();
    drop(file);
    let (_, second) = c.create("region", "png").unwrap();
    assert_ne!(first, second);
    assert_eq!(std::fs::read(first).unwrap(), b"first");
}

unsafe fn verify_interactions() {
    let hidden = window("Controls", WS_POPUP, WS_EX_TOOLWINDOW, Area::default()).unwrap();
    let (send, _recv) = mpsc::channel();
    let c = Config {
        dir: r"C:\Pictures\Glimvo".into(),
        keys: "Ctrl+Alt+F18 Ctrl+Alt+F19 Ctrl+Alt+F20 Ctrl+Alt+F21 Ctrl+Alt+F22".into(),
        language: "ar".into(),
        ..Default::default()
    };
    let mut app = App::new(hidden, c, send);
    let held = RegisterHotKey(hidden, 99, MOD_CONTROL | MOD_ALT, VK_F18 as _);
    app.busy = hotkey::register(hidden, &app.c).unwrap();
    assert_eq!(app.busy & 1, 1);
    if held != 0 {
        UnregisterHotKey(hidden, 99);
    }
    hotkey::clear(hidden);
    let sample = Arc::new(Shot {
        redacted: false,
        w: 48,
        h: 32,
        data: [205, 20, 132, 0].repeat(48 * 32),
    });
    app.editor = Some(editor::Editor::shared(Arc::clone(&sample), "region").unwrap());
    app.run(7).unwrap();
    let panel = app.settings.as_ref().unwrap();
    assert!(theme::selected(panel.item(settings::LANG + 1)));
    app.preference_event(WM_COMMAND, settings::LANG as _)
        .unwrap();
    assert!(!i18n::rtl());
    assert_eq!(Config::read(&settings_path()).unwrap().language, "en");
    assert_eq!(app.settings.as_ref().unwrap().text(101), "Apply");
    assert_eq!(app.editor.as_ref().unwrap().p.text(101), "Done");
    assert!(Arc::ptr_eq(&app.editor.as_ref().unwrap().shot, &sample));
    app.preference_event(WM_COMMAND, ui::RESET as isize)
        .unwrap();
    assert_eq!(
        app.settings.as_ref().unwrap().read().unwrap().keys,
        hotkey::DEFAULTS
    );
    assert!(app.settings.as_ref().unwrap().draft().history);
    app.preference_event(WM_COMMAND, 24).unwrap();
    assert!(app.settings.as_ref().unwrap().draft().cursor);
    app.preference_event(WM_COMMAND, 25).unwrap();
    app.preference_event(WM_COMMAND, 29).unwrap();
    let draft = app.settings.as_ref().unwrap().read().unwrap();
    assert!(draft.copy && !draft.history);
    app.preference_event(WM_COMMAND, 21).unwrap();
    app.preference_event(WM_COMMAND, 24).unwrap();
    let manual = app.settings.as_ref().unwrap().draft();
    assert!(!manual.copy && manual.history);
    app.preference_event(WM_COMMAND, 21).unwrap();
    assert_eq!(draft.fps, 60);
    assert!(!draft.cursor);
    app.preference_event(WM_COMMAND, 23).unwrap();
    assert!(!app.settings.as_ref().unwrap().read().unwrap().toast);
    let mut toast = toast::Toast::new(toast::Preview {
        shot: sample,
        kind: "region",
        generation: 0,
        directory: app.c.dir.clone(),
    })
    .unwrap();
    let mut r = RECT::default();
    GetClientRect(toast.hwnd, &mut r);
    let left = 4 | (((r.bottom - 6) as isize) << 16);
    assert_eq!(toast.action(left), Some(0));
    i18n::select("ar");
    assert_eq!(toast.action(left), Some(3));
    toast.moved(left);
    assert!(toast.paused());
    assert!(toast.leave());
    assert!(!toast.paused());
    DestroyWindow(hidden);
}
unsafe fn verify_export_retry(ed: editor::Editor) {
    let handle = ed.p.hwnd;
    let (send, recv) = mpsc::channel();
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let c = Config {
        dir: root.join("Cargo.toml"),
        copy: false,
        save: true,
        ..Default::default()
    };
    assert_eq!(ui::apply(&c), Err(tr!(FolderFile).into()));
    let mut app = App::new(null_mut(), c, send);
    let original = Arc::clone(&ed.shot);
    app.editor = Some(ed);
    app.jobs = 2;
    assert!(app.event(handle, WM_COMMAND, ui::APPLY as _).is_err());
    assert!(app.editor.is_some() && !app.exporting);
    app.jobs = 0;
    for succeeds in [false, true] {
        if succeeds {
            app.c.dir = root.join("tmp").join("retry");
        }
        app.event(handle, WM_COMMAND, ui::APPLY as _).unwrap();
        assert!(app.exporting);
        app.event(handle, WM_COMMAND, ui::APPLY as _).unwrap();
        assert_eq!(app.jobs, 1);
        let Completion::Finished(job, result, _) = recv
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap()
        else {
            panic!("unexpected editor request")
        };
        assert!(job == Job::Edit);
        assert_eq!(result.is_ok(), succeeds);
        app.jobs -= 1;
        app.finish_edit(result.is_ok());
        if succeeds {
            assert!(app.editor.is_none())
        } else {
            assert!(Arc::ptr_eq(&original, &app.editor.as_ref().unwrap().shot));
        }
    }
}
#[test]
fn png_round_trip() {
    let s = Shot {
        redacted: false,
        w: 2,
        h: 1,
        data: vec![23, 45, 67, 0, 1, 2, 3, 0],
    };
    let mut bytes = vec![];
    s.png(&mut bytes).unwrap();
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .unwrap();
    let mut out = [0; 6];
    reader.next_frame(&mut out).unwrap();
    assert_eq!(out, [67, 45, 23, 3, 2, 1]);
}
