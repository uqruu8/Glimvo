use super::*;
pub const APP: *const u16 = 101 as _;
pub unsafe fn make(recording: bool) -> HICON {
    let size = GetSystemMetrics(SM_CXSMICON).clamp(16, 64);
    LoadImageW(
        GetModuleHandleW(null_mut()),
        if recording { 102 as _ } else { APP },
        IMAGE_ICON,
        size,
        size,
        LR_DEFAULTCOLOR,
    )
}
