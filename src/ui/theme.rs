use super::*;
use windows_sys::Win32::{
    Graphics::Dwm::DwmSetWindowAttribute,
    UI::Controls::{DRAWITEMSTRUCT, ODS_FOCUS, ODS_SELECTED, ODT_BUTTON},
};

pub const fn rgb(hex: u32) -> u32 {
    ((hex & 255) << 16) | (hex & 0xff00) | (hex >> 16)
}
pub const BASE: u32 = rgb(0x151019);
pub const SURFACE: u32 = rgb(0x2D2035);
pub const ACCENT: u32 = rgb(0xC69BFF);
pub const INK: u32 = rgb(0xFFF0DA);
const PRESSED: u32 = rgb(0x584066);

pub unsafe fn titlebar(hwnd: HWND) {
    titlebar_mode(hwnd, true)
}
pub unsafe fn titlebar_mode(hwnd: HWND, dark: bool) {
    let on = i32::from(dark);
    for attribute in [20, 19] {
        if DwmSetWindowAttribute(
            hwnd,
            attribute,
            (&raw const on).cast(),
            size_of::<i32>() as _,
        ) >= 0
        {
            break;
        }
    }
}
pub unsafe fn control(dc: HDC, msg: u32) -> isize {
    let color = if matches!(msg, WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX) {
        SURFACE
    } else {
        BASE
    };
    SetBkColor(dc, color);
    SetTextColor(dc, INK);
    SetDCBrushColor(dc, color);
    GetStockObject(DC_BRUSH) as _
}
pub unsafe fn background(hwnd: HWND, dc: HDC) {
    let mut r = RECT::default();
    GetClientRect(hwnd, &mut r);
    SetDCBrushColor(dc, BASE);
    FillRect(dc, &r, GetStockObject(DC_BRUSH));
}
pub unsafe fn selected(h: HWND) -> bool {
    GetWindowLongPtrW(h, GWLP_USERDATA) & 1 != 0
}
unsafe extern "system" fn hover(
    h: HWND,
    msg: u32,
    w: usize,
    l: isize,
    _: usize,
    _: usize,
) -> isize {
    let flags = GetWindowLongPtrW(h, GWLP_USERDATA);
    if msg == WM_MOUSEMOVE && flags & 2 == 0 {
        let mut track = TRACKMOUSEEVENT {
            cbSize: size_of::<TRACKMOUSEEVENT>() as _,
            dwFlags: TME_LEAVE,
            hwndTrack: h,
            dwHoverTime: 0,
        };
        if TrackMouseEvent(&mut track) != 0 {
            SetWindowLongPtrW(h, GWLP_USERDATA, flags | 2);
            InvalidateRect(h, null_mut(), 0);
        }
    } else if msg == LEAVE {
        SetWindowLongPtrW(h, GWLP_USERDATA, flags & !2);
        InvalidateRect(h, null_mut(), 0);
    }
    DefSubclassProc(h, msg, w, l)
}
pub unsafe fn watch(h: HWND) {
    SetWindowSubclass(h, Some(hover), 1, 0);
}
pub unsafe fn button(item: &DRAWITEMSTRUCT) -> bool {
    if item.CtlType != ODT_BUTTON {
        return false;
    }
    let dc = item.hDC;
    let rc = item.rcItem;
    let saved = SaveDC(dc);
    let primary = item.CtlID == ui::APPLY as u32 || selected(item.hwndItem);
    let disabled = item.itemState & windows_sys::Win32::UI::Controls::ODS_DISABLED != 0;
    let hovered = !disabled && GetWindowLongPtrW(item.hwndItem, GWLP_USERDATA) & 2 != 0;
    let pressed = item.itemState & ODS_SELECTED != 0;
    let mut buf = [0u16; 128];
    let n = GetWindowTextW(item.hwndItem, buf.as_mut_ptr(), 128);
    let fill = if pressed {
        PRESSED
    } else if primary && hovered {
        rgb(0xC4B4FF)
    } else if primary {
        ACCENT
    } else if hovered {
        rgb(0x39314F)
    } else {
        SURFACE
    };
    SetDCBrushColor(dc, BASE);
    FillRect(dc, &rc, GetStockObject(DC_BRUSH));
    SelectObject(dc, GetStockObject(DC_BRUSH));
    SelectObject(dc, GetStockObject(DC_PEN));
    SetDCBrushColor(dc, fill);
    SetDCPenColor(
        dc,
        if item.itemState & ODS_FOCUS != 0 {
            INK
        } else {
            fill
        },
    );
    let radius = (rc.bottom - rc.top) / 3;
    RoundRect(dc, rc.left, rc.top, rc.right, rc.bottom, radius, radius);
    let font = SendMessageW(item.hwndItem, WM_GETFONT, 0, 0);
    SelectObject(dc, font as _);
    SetBkMode(dc, TRANSPARENT as _);
    SetTextColor(
        dc,
        if disabled {
            rgb(0x9d91a5)
        } else if primary && !pressed {
            BASE
        } else {
            INK
        },
    );

    let mut bounds = rc;
    let icon = if primary && !pressed { BASE } else { ACCENT };
    if editor::tool_icon(dc, item.CtlID as usize, rc, icon) {
        bounds.top += (rc.bottom - rc.top) * 5 / 12;
    }
    DrawTextW(
        dc,
        buf.as_ptr(),
        n,
        &mut bounds,
        DT_SINGLELINE
            | DT_CENTER
            | DT_VCENTER
            | DT_NOPREFIX
            | if i18n::rtl() { DT_RTLREADING } else { 0 },
    );
    RestoreDC(dc, saved);
    true
}
pub unsafe fn select(parent: HWND, id: usize, active: bool) {
    mark(GetDlgItem(parent, id as _), active)
}
pub unsafe fn mark(child: HWND, active: bool) {
    SetWindowLongPtrW(
        child,
        GWLP_USERDATA,
        (GetWindowLongPtrW(child, GWLP_USERDATA) & !1) | active as isize,
    );
    InvalidateRect(child, null_mut(), 0);
}
