use super::*;
use std::{ffi::c_void, path::Path};
use windows_sys::{Win32::System::Com::*, core::GUID};

const DIALOG: GUID = GUID::from_u128(0x42f85136_db7e_439c_85f1_e4075d135fc8);
const ITEM: GUID = GUID::from_u128(0x43826d1e_e718_42ee_bc55_a1e261c37bfe);
type Ptr = *mut c_void;
type Hr = i32;

#[repr(C)]
struct Unknown {
    query_and_add: [usize; 2],
    release: unsafe extern "system" fn(Ptr) -> u32,
}
#[repr(C)]
struct FileDialog {
    base: Unknown,
    show: unsafe extern "system" fn(Ptr, HWND) -> Hr,
    filters_and_events: [usize; 5],
    set_options: unsafe extern "system" fn(Ptr, u32) -> Hr,
    get_options: unsafe extern "system" fn(Ptr, *mut u32) -> Hr,
    default_folder: usize,
    set_folder: unsafe extern "system" fn(Ptr, Ptr) -> Hr,
    selection_and_filename: [usize; 4],
    title: unsafe extern "system" fn(Ptr, *const u16) -> Hr,
    button_labels: [usize; 2],
    result: unsafe extern "system" fn(Ptr, *mut Ptr) -> Hr,
}
#[repr(C)]
struct ShellItem {
    base: Unknown,
    bind_and_parent: [usize; 2],
    name: unsafe extern "system" fn(Ptr, i32, *mut *mut u16) -> Hr,
}
struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
struct Object(Ptr);
impl Object {
    unsafe fn table<T>(&self) -> &T {
        &**self.0.cast::<*const T>()
    }
}
impl Drop for Object {
    fn drop(&mut self) {
        unsafe {
            (self.table::<Unknown>().release)(self.0);
        }
    }
}
fn check(hr: Hr) -> Result<(), String> {
    if hr < 0 {
        Err(tr!(FolderError, format!("0x{:08X}", hr as u32)))
    } else {
        Ok(())
    }
}
unsafe fn dialog() -> Result<Object, String> {
    let mut raw = null_mut();
    check(CoCreateInstance(
        &FileOpenDialog,
        null_mut(),
        CLSCTX_INPROC_SERVER,
        &DIALOG,
        &mut raw,
    ))?;
    if raw.is_null() {
        return Err(tr!(OpenFailed).into());
    }
    let object = Object(raw);
    let v = object.table::<FileDialog>();
    let mut opts = 0;
    check((v.get_options)(raw, &mut opts))?;
    check((v.set_options)(
        raw,
        opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_DONTADDTORECENT,
    ))?;
    check((v.title)(raw, wide(tr!(Folder)).as_ptr()))?;
    Ok(object)
}
unsafe fn item(path: &Path) -> Result<Object, String> {
    let mut ptr = null_mut();
    check(SHCreateItemFromParsingName(
        wide(&path.to_string_lossy()).as_ptr(),
        null_mut(),
        &ITEM,
        &mut ptr,
    ))?;
    if ptr.is_null() {
        return Err(tr!(OpenFailed).into());
    }
    Ok(Object(ptr))
}
unsafe fn path(item: Object) -> Result<String, String> {
    let mut text = null_mut();
    check((item.table::<ShellItem>().name)(
        item.0,
        SIGDN_FILESYSPATH,
        &mut text,
    ))?;
    if text.is_null() {
        return Err(tr!(FolderPath).into());
    }
    let mut len = 0;
    while len < 32768 && *text.add(len) != 0 {
        len += 1
    }
    let result = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
    CoTaskMemFree(text.cast());
    if !valid_folder(Path::new(&result)) {
        return Err(tr!(FolderPath).into());
    }
    Ok(result)
}
pub fn pick(owner: HWND, initial: &str) -> Result<Option<String>, String> {
    unsafe {
        check(CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED as _))?;
        let _apt = Apartment;
        let d = dialog()?;
        let v = d.table::<FileDialog>();
        if valid_folder(Path::new(initial))
            && let Ok(current) = item(Path::new(initial))
        {
            (v.set_folder)(d.0, current.0);
        }
        let hr = (v.show)(d.0, owner);
        if hr as u32 == 0x800704c7 {
            return Ok(None);
        }
        check(hr)?;
        let mut ptr = null_mut();
        check((v.result)(d.0, &mut ptr))?;
        if ptr.is_null() {
            return Err(tr!(OpenFailed).into());
        }
        path(Object(ptr)).map(Some)
    }
}
pub fn ensure(path: &Path) -> Result<(), String> {
    if !valid_folder(path) {
        return Err(tr!(FolderPath).into());
    }
    if path.is_file() {
        return Err(tr!(FolderFile).into());
    }
    std::fs::create_dir_all(path).map_err(|e| tr!(FolderError, e))
}
pub fn open_releases(owner: HWND) -> Result<(), String> {
    unsafe {
        check(CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED as _))?;
        let _apt = Apartment;
        let status = ShellExecuteW(
            owner,
            windows_sys::w!("open"),
            windows_sys::w!("https://github.com/uqruu8/Glimvo/releases/latest"),
            null_mut(),
            null_mut(),
            SW_SHOWNORMAL,
        );
        if status as isize <= 32 {
            return Err(tr!(BrowserFailed).into());
        }
        Ok(())
    }
}

pub fn open(path: &Path) -> Result<(), String> {
    ensure(path)?;
    unsafe {
        check(CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED as _))?;
        let _apt = Apartment;
        let mut id = null_mut();
        check(SHParseDisplayName(
            wide(&path.to_string_lossy()).as_ptr(),
            null_mut(),
            &mut id,
            0,
            null_mut(),
        ))?;
        if id.is_null() {
            return Err(tr!(OpenFailed).into());
        }
        let status = SHOpenFolderAndSelectItems(id, 0, std::ptr::null(), 0);
        CoTaskMemFree(id.cast());
        check(status)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_picker_without_showing() {
        unsafe {
            check(CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED as _)).unwrap();
            let _apt = Apartment;
            let d = dialog().unwrap();
            let v = d.table::<FileDialog>();
            let mut opts = 0;
            check((v.get_options)(d.0, &mut opts)).unwrap();
            assert_ne!(opts & FOS_PICKFOLDERS, 0);
            let root = Path::new(env!("CARGO_MANIFEST_DIR"));
            let current = item(root).unwrap();
            check((v.set_folder)(d.0, current.0)).unwrap();
            assert!(
                path(current)
                    .unwrap()
                    .eq_ignore_ascii_case(root.to_str().unwrap())
            );
        }
    }
}
