use super::*;

pub(super) const TOOLS: [usize; 10] = [
    ARROW, BOX, ELLIPSE, PEN, TEXT, STEP, HIGHLIGHT, CROP, PIXEL, REDACT,
];
pub(super) const SIDE: i32 = 218;
pub(super) const HEADER: i32 = 44;

fn columns(width: i32, height: i32) -> i32 {
    if width >= 740 && height >= 458 {
        2
    } else if width >= 740 {
        10
    } else {
        5
    }
}

pub(super) fn is_sidebar(r: RECT, dpi: i32) -> bool {
    columns(r.right * 96 / dpi, r.bottom * 96 / dpi) == 2
}

pub(super) fn text_field_rect(r: RECT, dpi: i32) -> RECT {
    let width = r.right * 96 / dpi;
    let cols = columns(width, r.bottom * 96 / dpi);
    let [x, y, w, h] = match cols {
        2 => [14 + 74, 344, SIDE - 28 - 74, 34],
        5 => [12 + 44, 152, (width - 24 - 8) / 2 - 44, 32],
        _ => [12 + 44, 100, 143 - 44, 32],
    };
    let [mut sx, sy, sw, sh] = ui::scaled([x, y, w, h], dpi);
    if i18n::rtl() {
        sx = r.right - sx - sw;
    }
    RECT {
        left: sx,
        top: sy,
        right: sx + sw,
        bottom: sy + sh,
    }
}

pub(super) fn canvas(mut r: RECT, dpi: i32) -> RECT {
    let cols = columns(r.right * 96 / dpi, r.bottom * 96 / dpi);
    let pad = 12 * dpi / 96;
    let (top, side) = match cols {
        2 => (92 * dpi / 96, (SIDE + 12) * dpi / 96),
        5 => (234 * dpi / 96, pad),
        _ => (142 * dpi / 96, pad),
    };
    r.top = top;
    r.bottom -= pad;
    if cols == 2 && i18n::rtl() {
        r.left += pad;
        r.right -= side;
    } else if cols == 2 {
        r.left = side;
        r.right -= pad;
    } else {
        r.left += pad;
        r.right -= pad;
    }
    r
}

pub(super) unsafe fn contains(p: &Panel, (x, y): Pt) -> bool {
    let mut r = RECT::default();
    GetClientRect(p.hwnd, &mut r);
    let r = canvas(r, p.scale);
    (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y)
}

pub(super) unsafe fn arrange(p: &Panel, tool: usize) {
    let mut r = RECT::default();
    GetClientRect(p.hwnd, &mut r);
    if r.right == 0 {
        return;
    }
    let width = r.right * 96 / p.scale;
    let cols = columns(width, r.bottom * 96 / p.scale);
    let place = |id, x, y, w, h| {
        let [x, y, w, h] = ui::scaled([x, y, w, h], p.scale);
        let left = if i18n::rtl() { r.right - x - w } else { x };
        MoveWindow(p.item(id), left, y, w, h, 0);
    };

    place(ui::MINIMIZE, width - 114, 8, 32, 28);
    place(ui::MAXIMIZE, width - 78, 8, 32, 28);
    place(ui::CLOSE, width - 42, 8, 32, 28);

    let mut x = 12;
    for (i, id) in TOOLS.into_iter().enumerate() {
        let n = i as i32;
        match cols {
            2 => place(
                id,
                14 + n % 2 * 98,
                56 + n / 2 * 54 + if n >= 8 { 6 } else { 0 },
                92,
                48,
            ),
            5 => {
                let w = (width - 20) / 5;
                place(id, 12 + n % 5 * w, 46 + n / 5 * 52, w - 6, 46);
            }
            _ => {
                let w = [65, 54, 75, 52, 54, 62, 92, 66, 82, 79][i];
                place(id, x, 46, w, 46);
                x += w + if n == 7 { 10 } else { 4 };
            }
        }
    }
    let (x, y, w) = match cols {
        2 => (14, 344, SIDE - 28),
        5 => (12, 152, width - 24),
        _ => (12, 100, 294),
    };
    if cols == 2 && r.bottom >= 496 * p.scale / 96 {
        place(MOVE_HINT, x, 434, w, 56);
    } else {
        place(MOVE_HINT, 0, 0, 0, 0);
    }
    if cols == 2 {
        place(COLOR, x, y, w, 34);
        place(WEIGHT, x, y + 42, w, 34);
        place(215, x, y + 5, 70, 24);
        place(LABEL as usize, x + 82, y + 7, w - 90, 20);
        place(
            208,
            x,
            y,
            w,
            if matches!(tool, CROP | REDACT) {
                72
            } else {
                40
            },
        );
    } else {
        place(COLOR, x, y, (w - 8) / 2, 32);
        place(WEIGHT, x + (w + 8) / 2, y, (w - 8) / 2, 32);
        place(215, x, y + 4, 42, 24);
        place(LABEL as usize, x + 50, y + 6, (w - 8) / 2 - 56, 20);
        place(
            208,
            x,
            y,
            if matches!(tool, CROP | REDACT) {
                w
            } else {
                (w - 8) / 2
            },
            32,
        );
    }
    let (x, y) = match cols {
        2 => (SIDE + 12, 50),
        5 => (12, 192),
        _ => (318, 100),
    };
    place(UNDO, x, y, 72, 32);
    place(REDO, x + 78, y, 72, 32);
    place(209, x + 158, y, 66, 32);
    place(ui::CANCEL, width - 198, y, 88, 32);
    place(ui::APPLY, width - 102, y, 90, 32);
    RedrawWindow(
        p.hwnd,
        null_mut(),
        null_mut(),
        RDW_INVALIDATE | RDW_ALLCHILDREN,
    );
}
