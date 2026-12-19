use std::path::{Path, PathBuf};

/// Opens a native OS folder picker dialog and returns the selected directory path.
#[cfg(target_os = "windows")]
pub fn pick_folder_dialog(owner_hwnd: isize, title: &str) -> Option<PathBuf> {
    use core::ffi::c_void;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    #[repr(C)]
    struct BrowseInfoW {
        hwnd_owner: isize,
        pidl_root: *const c_void,
        psz_display_name: *mut u16,
        lpsz_title: *const u16,
        ul_flags: u32,
        lpfn: *const c_void,
        l_param: isize,
        i_image: i32,
    }

    #[link(name = "shell32")]
    extern "system" {
        fn SHBrowseForFolderW(lpbi: *mut BrowseInfoW) -> *mut c_void;
        fn SHGetPathFromIDListW(pidl: *const c_void, psz_path: *mut u16) -> i32;
    }

    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> i32;
        fn CoUninitialize();
        fn CoTaskMemFree(pv: *mut c_void);
    }

    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const BIF_RETURNONLYFSDIRS: u32 = 0x0000_0001;
    const BIF_EDITBOX: u32 = 0x0000_0010;
    const BIF_NEWDIALOGSTYLE: u32 = 0x0000_0040;
    const MAX_PATH: usize = 260;

    let title_wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let mut display_name = vec![0u16; MAX_PATH];

    unsafe {
        let hr = CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED);
        let should_uninit = hr >= 0;

        let mut bi = BrowseInfoW {
            hwnd_owner: owner_hwnd,
            pidl_root: std::ptr::null(),
            psz_display_name: display_name.as_mut_ptr(),
            lpsz_title: title_wide.as_ptr(),
            ul_flags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE | BIF_EDITBOX,
            lpfn: std::ptr::null(),
            l_param: 0,
            i_image: 0,
        };

        let pidl = SHBrowseForFolderW(&mut bi);
        let result = if !pidl.is_null() {
            let mut path_buf = vec![0u16; 32768];
            let ok = SHGetPathFromIDListW(pidl, path_buf.as_mut_ptr());
            CoTaskMemFree(pidl);
            if ok != 0 {
                let len = path_buf
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(path_buf.len());
                let os_str = OsString::from_wide(&path_buf[..len]);
                let p = PathBuf::from(os_str);
                if p.as_os_str().is_empty() {
                    None
                } else {
                    Some(p)
                }
            } else {
                None
            }
        } else {
            None
        };

        if should_uninit {
            CoUninitialize();
        }

        result
    }
}

#[cfg(not(target_os = "windows"))]
pub fn pick_folder_dialog(_owner_hwnd: isize, _title: &str) -> Option<PathBuf> {
    None
}

/// Opens the specified directory in the OS file manager.
pub fn open_folder_in_explorer(dir: &Path) -> Result<(), String> {
    if !dir.exists() {
        let _ = std::fs::create_dir_all(dir);
    }

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer.exe")
            .arg(dir)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Failed to open Explorer: {e}"))
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = dir;
        Err("Opening folder is only supported on Windows in this build".to_string())
    }
}
