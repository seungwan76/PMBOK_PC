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

/// Filter specification for the native Save File Dialog.
#[derive(Debug, Clone)]
pub struct FileFilter {
    pub name: String,
    pub extensions: Vec<String>,
}

/// Sanitize a proposed filename so Windows Save As dialogs never reject it.
pub fn sanitize_default_filename(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| match c {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if (c as u32) < 0x20 => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.');
    if trimmed.is_empty() {
        "export.json".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn resolve_default_extension(filename: &str, filters: &[FileFilter]) -> Option<String> {
    if let Some((_, ext)) = filename.rsplit_once('.') {
        let lower = ext.trim().to_ascii_lowercase();
        if !lower.is_empty() && lower.len() <= 16 && lower.chars().all(|c| c.is_ascii_alphanumeric())
        {
            return Some(lower);
        }
    }
    filters
        .first()
        .and_then(|f| f.extensions.first())
        .map(|e| e.trim_start_matches('.').to_ascii_lowercase())
        .filter(|e| !e.is_empty())
}

/// Ensure the chosen path carries an appropriate extension if the user omitted it.
pub fn ensure_extension(mut path: PathBuf, default_ext: Option<&str>) -> PathBuf {
    if let Some(ext) = default_ext {
        if path.extension().is_none() && !ext.is_empty() {
            path.set_extension(ext);
        }
    }
    path
}

#[cfg(target_os = "windows")]
pub fn show_save_file_dialog(
    owner_hwnd: isize,
    title: &str,
    default_filename: &str,
    initial_dir: Option<&PathBuf>,
    filters: &[FileFilter],
) -> Result<Option<PathBuf>, String> {
    use core::ffi::c_void;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;

    #[repr(C)]
    struct OpenFileNameW {
        l_struct_size: u32,
        hwnd_owner: isize,
        h_instance: isize,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_custom_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: isize,
        lpfn_hook: isize,
        lp_template_name: *const u16,
        pv_reserved: *mut c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }

    #[link(name = "comdlg32")]
    extern "system" {
        fn GetSaveFileNameW(lpofn: *mut OpenFileNameW) -> i32;
        fn CommDlgExtendedError() -> u32;
    }

    const OFN_OVERWRITEPROMPT: u32 = 0x0000_0002;
    const OFN_HIDEREADONLY: u32 = 0x0000_0004;
    const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
    const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
    const OFN_EXPLORER: u32 = 0x0008_0000;

    fn to_wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    let mut filter_wide: Vec<u16> = Vec::new();
    for f in filters {
        let patterns: Vec<String> = f
            .extensions
            .iter()
            .map(|e| format!("*.{}", e.trim_start_matches('.')))
            .collect();
        if patterns.is_empty() {
            continue;
        }
        let label = format!("{} ({})", f.name, patterns.join(", "));
        let pattern_str = patterns.join(";");
        filter_wide.extend(label.encode_utf16());
        filter_wide.push(0);
        filter_wide.extend(pattern_str.encode_utf16());
        filter_wide.push(0);
    }
    filter_wide.extend("All Files (*.*)".encode_utf16());
    filter_wide.push(0);
    filter_wide.extend("*.*".encode_utf16());
    filter_wide.push(0);
    filter_wide.push(0);

    let safe_name = sanitize_default_filename(default_filename);
    let mut file_buf = vec![0u16; 32768];
    let name_wide: Vec<u16> = safe_name.encode_utf16().collect();
    let copy_len = name_wide.len().min(file_buf.len() - 1);
    file_buf[..copy_len].copy_from_slice(&name_wide[..copy_len]);

    let title_wide = to_wide_null(title);
    let initial_dir_wide = initial_dir.and_then(|d| {
        if d.is_dir() {
            Some(to_wide_null(&d.to_string_lossy()))
        } else {
            None
        }
    });
    let def_ext = resolve_default_extension(&safe_name, filters);
    let def_ext_wide = def_ext.as_deref().map(to_wide_null);

    let mut ofn = OpenFileNameW {
        l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
        hwnd_owner: owner_hwnd,
        h_instance: 0,
        lpstr_filter: filter_wide.as_ptr(),
        lpstr_custom_filter: std::ptr::null_mut(),
        n_max_custom_filter: 0,
        n_filter_index: 1,
        lpstr_file: file_buf.as_mut_ptr(),
        n_max_file: file_buf.len() as u32,
        lpstr_file_title: std::ptr::null_mut(),
        n_max_file_title: 0,
        lpstr_initial_dir: initial_dir_wide
            .as_ref()
            .map_or(std::ptr::null(), |v| v.as_ptr()),
        lpstr_title: title_wide.as_ptr(),
        flags: OFN_OVERWRITEPROMPT
            | OFN_HIDEREADONLY
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | OFN_EXPLORER,
        n_file_offset: 0,
        n_file_extension: 0,
        lpstr_def_ext: def_ext_wide
            .as_ref()
            .map_or(std::ptr::null(), |v| v.as_ptr()),
        l_cust_data: 0,
        lpfn_hook: 0,
        lp_template_name: std::ptr::null(),
        pv_reserved: std::ptr::null_mut(),
        dw_reserved: 0,
        flags_ex: 0,
    };

    let ok = unsafe { GetSaveFileNameW(&mut ofn) };
    if ok == 0 {
        let err_code = unsafe { CommDlgExtendedError() };
        if err_code == 0 {
            return Ok(None); // User canceled
        }
        return Err(format!("Save dialog error (code 0x{err_code:X})"));
    }

    let end = file_buf
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(file_buf.len());
    let mut path = PathBuf::from(OsString::from_wide(&file_buf[..end]));
    if let Some(ref ext) = def_ext {
        if path.extension().is_none() && !ext.is_empty() {
            path.set_extension(ext);
        }
    }
    Ok(Some(path))
}

#[cfg(not(target_os = "windows"))]
pub fn show_save_file_dialog(
    _owner_hwnd: isize,
    _title: &str,
    _default_filename: &str,
    _initial_dir: Option<&PathBuf>,
    _filters: &[FileFilter],
) -> Result<Option<PathBuf>, String> {
    Err("Native Save File dialog is only supported on Windows in this build".to_string())
}
