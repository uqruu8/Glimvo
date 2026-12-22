use super::*;

pub(super) const TOOLS: [usize; 10] = [
    ARROW, BOX, ELLIPSE, PEN, TEXT, STEP, HIGHLIGHT, CROP, PIXEL, REDACT,
];
const SIDE: i32 = 218;

fn columns(width: i32, height: i32) -> i32 {
    if width >= 740 && height >= 458 {
        2
    } else if width >= 740 {
        10
    } else {
        5
    }
}

pub(super) fn canvas(mut r: RECT, dpi: i32) -> RECT {
    let cols = columns(r.right * 96 / dpi, r.bottom * 96 / dpi);
    r.top = match cols {
        2 => {
            let side = SIDE * dpi / 96;
            if i18n::rtl() {
                r.right -= side;
            } else {
                r.left = side;
            }
            54
        }
        5 => 200,
        _ => 104,
    } * dpi
        / 96;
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
    let mut x = 10;
    for (i, id) in TOOLS.into_iter().enumerate() {
        let n = i as i32;
        match cols {
            2 => place(
                id,
                12 + n % 2 * 100,
                64 + n / 2 * 56 + if n >= 8 { 8 } else { 0 },
                94,
                50,
            ),
            5 => {
                let w = (width - 14) / 5;
                place(id, 9 + n % 5 * w, 8 + n / 5 * 53, w - 4, 48);
            }
            _ => {
                let w = [65, 54, 75, 52, 54, 62, 92, 66, 82, 79][i];
                place(id, x, 8, w, 48);
                x += w + if n == 7 { 12 } else { 4 };
            }
        }
    }
    let (x, y, w) = match cols {
        2 => (12, 362, SIDE - 24),
        5 => (10, 116, width - 20),
        _ => (10, 63, 294),
    };
    if cols == 2 && r.bottom >= 528 * p.scale / 96 {
        place(MOVE_HINT, x, 468, w, 56);
    } else {
        place(MOVE_HINT, 0, 0, 0, 0);
    }
    if cols == 2 {
        place(COLOR, x, y, w, 36);
        place(WEIGHT, x, y + 42, w, 36);
        place(215, x, y + 9, 72, 24);
        place(LABEL as usize, x + 76, y + 2, w - 76, 32);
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
        place(COLOR, x, y, (w - 6) / 2, 32);
        place(WEIGHT, x + (w + 6) / 2, y, (w - 6) / 2, 32);
        place(215, x, y + 6, 42, 24);
        place(LABEL as usize, x + 44, y + 2, (w - 6) / 2 - 44, 28);
        place(
            208,
            x,
            y,
            if matches!(tool, CROP | REDACT) {
                w
            } else {
                (w - 6) / 2
            },
            32,
        );
    }
    let (x, y) = match cols {
        2 => (12, 11),
        5 => (10, 156),
        _ => (316, 63),
    };
    place(UNDO, x, y, 72, 32);
    place(REDO, x + 77, y, 72, 32);
    place(209, x + 160, y, 66, 32);
    place(ui::CANCEL, width - 192, y, 89, 32);
    place(ui::APPLY, width - 98, y, 87, 32);
    RedrawWindow(
        p.hwnd,
        null_mut(),
        null_mut(),
        RDW_INVALIDATE | RDW_ALLCHILDREN,
    );
}
