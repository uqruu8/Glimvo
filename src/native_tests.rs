use super::*;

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
    for _ in 0..16 {
        let mut frame = screen::Surface::new(80, 45).unwrap();
        frame.grab(desk).unwrap();
        frame.pointer(desk);
    }
    let count = handles();
    println!("GDI objects before and after 16 capture cycles: {initial} / {count}");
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
    let mut r = RECT::default();
    GetWindowRect(panel.hwnd, &mut r);
    r.right -= r.left;
    r.bottom -= r.top;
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
    let surface = screen::Surface::new(r.right, r.bottom).unwrap();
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
    surface
        .region(Area::between((0, 0), (r.right, r.bottom)))
        .unwrap()
        .png(file)
        .unwrap();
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
            GetWindowRect(GetDlgItem(panel.hwnd, 11), &mut r);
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
                let font = SendMessageW(GetDlgItem(p.hwnd, 11), WM_GETFONT, 0, 0);
                let prev = SelectObject(dc, font as _);
                let mut child = GetWindow(p.hwnd, GW_CHILD);
                while !child.is_null() {
                    if GetDlgCtrlID(child) == 0 {
                        let mut buf = [0u16; 256];
                        let n = GetWindowTextW(child, buf.as_mut_ptr(), 256);
                        let mut r = RECT::default();
                        GetClientRect(child, &mut r);
                        let h = r.bottom;
                        DrawTextW(
                            dc,
                            buf.as_ptr(),
                            n,
                            &mut r,
                            DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX,
                        );
                        assert!(
                            r.bottom <= h,
                            "Clipped at {dpi} DPI: {}",
                            String::from_utf16_lossy(&buf[..n as usize])
                        );
                    }
                    child = GetWindow(child, GW_HWNDNEXT);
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
            GetWindowLongW(GetDlgItem(ar.hwnd, 11), GWL_EXSTYLE) as u32 & WS_EX_RTLREADING,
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
        assert!(theme::selected(GetDlgItem(
            ar.hwnd,
            (settings::LANG + 1) as _
        )));
        assert_eq!(ar.read().unwrap().language, "ar");

        assert_eq!(panel.read().unwrap(), config);
        let shot = Shot {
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
        let mut view = View {
            hwnd: hidden,
            r: Area {
                x: -100,
                y: -10,
                w: 100,
                h: 100,
            },
            shot: surface,
            start: Some((85, 90)),
            dragged: false,
            end: (85, 90),
            action: 1,
            previous: None,
            windows: vec![],
            hovered: None,
            hud: RECT::default(),
            font: ui::Panel::font(96),
        };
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
        let mut app = App::new(
            null_mut(),
            Config {
                edit: true,
                ..Default::default()
            },
            send,
        );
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
        for key in [13, 32] {
            app.editor = None;
            let r = Area::between((-100, -10), (0, 90));
            let hwnd = window("Keys", WS_POPUP, WS_EX_TOOLWINDOW, r).unwrap();
            let mut shot = screen::Surface::new(r.w, r.h).unwrap();
            shot.load(&Shot {
                w: r.w,
                h: r.h,
                data: [35, 11, 0, 0].repeat(10000),
            })
            .unwrap();
            let mut view = View {
                hwnd,
                r,
                shot,
                start: Some((10, 10)),
                dragged: false,
                end: (11, 12),
                action: 4,
                windows: vec![screen::Target {
                    area: Area::between((2, 4), (50, 28)),
                    title: "Synthetic".into(),
                    window: Default::default(),
                }],
                hovered: Some(0),
                hud: RECT::default(),
                font: ui::Panel::font(96),
                previous: Some(Area::between((-75, 0), (-55, 16))),
            };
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
            view.action = if key == 13 { 3 } else { 8 };
            view.start = None;
            app.view = Some(view);
            app.event(hwnd, WM_KEYDOWN, key).unwrap();
            assert!(app.view.is_none());
            let s = &app.editor.as_ref().unwrap().shot;
            assert_eq!((s.w, s.h), if key == 13 { (48, 24) } else { (20, 16) });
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
        w: 48,
        h: 32,
        data: [205, 20, 132, 0].repeat(48 * 32),
    });
    app.editor = Some(editor::Editor::shared(Arc::clone(&sample), "region").unwrap());
    app.run(7).unwrap();
    let panel = app.settings.as_ref().unwrap();
    assert!(theme::selected(GetDlgItem(
        panel.hwnd,
        (settings::LANG + 1) as _
    )));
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
        let (job, result, _) = recv
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap();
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
