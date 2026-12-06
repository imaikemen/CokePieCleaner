use std::path::{Path, PathBuf};

use log::{error, warn};
use slint::{ComponentHandle, Model};

use crate::{Callabler, GuiState, MainWindow};

pub(crate) fn connect_on_open_item(app: &MainWindow) {
    app.global::<Callabler>().on_open_item(move |path| {
        open_item_simple(path.as_str());
    });
    app.global::<Callabler>().on_open_parent(move |path| {
        let target = Path::new(path.as_str());
        let parent = target.parent().map(Path::to_path_buf);
        if item_exists_or_symlink(target) {
            reveal_in_file_manager(target.to_path_buf(), parent);
        } else if let Some(parent_path) = parent {
            open_item_simple(&parent_path.to_string_lossy());
        } else {
            error!("Failed to get parent path for \"{path}\"");
        }
    });
}

fn open_item_simple(path_to_open: &str) {
    if let Err(e) = open::that(path_to_open) {
        error!("Failed to open file: {e}");
    }
}

fn item_exists_or_symlink(path: &Path) -> bool {
    if std::fs::symlink_metadata(path).is_ok() {
        return true;
    }
    #[cfg(windows)]
    {
        let extended = win_reveal::to_extended_windows_path(path);
        if std::fs::symlink_metadata(&extended).is_ok() {
            return true;
        }
    }
    false
}

fn reveal_in_file_manager(target_path: PathBuf, fallback_parent: Option<PathBuf>) {
    #[cfg(windows)]
    {
        std::thread::spawn(move || {
            if win_reveal::reveal_item_in_explorer(&target_path) {
                return;
            }
            if let Some(parent) = fallback_parent {
                open_item_simple(&parent.to_string_lossy());
            } else if let Some(parent) = target_path.parent() {
                open_item_simple(&parent.to_string_lossy());
            }
        });
    }

    #[cfg(not(windows))]
    {
        if let Some(parent) = fallback_parent {
            open_item_simple(&parent.to_string_lossy());
        } else if let Some(parent) = target_path.parent() {
            open_item_simple(&parent.to_string_lossy());
        }
    }
}

fn get_row_parent_and_full_path(app: &MainWindow, id: usize) -> Option<(PathBuf, PathBuf)> {
    let active_tab = app.global::<GuiState>().get_active_tab();
    let model = active_tab.get_tool_model(app);
    let Some(model_data) = model.row_data(id) else {
        warn!("Row id {id} out of bounds for model with {} items", model.row_count());
        return None;
    };

    let path_idx = active_tab.get_str_path_idx();
    let name_idx = active_tab.get_str_name_idx();

    let Some(parent_str) = model_data.val_str.iter().nth(path_idx).map(|s| s.to_string()) else {
        warn!("Cannot find path at index {path_idx}, active tab - {active_tab:?}");
        return None;
    };
    let Some(name_str) = model_data.val_str.iter().nth(name_idx).map(|s| s.to_string()) else {
        warn!("Cannot find name at index {name_idx}, active tab - {active_tab:?}");
        return None;
    };

    if parent_str.is_empty() && name_str.is_empty() {
        return None;
    }

    let parent = PathBuf::from(&parent_str);
    let full = if name_str.is_empty() { parent.clone() } else { parent.join(&name_str) };
    Some((parent, full))
}

pub(crate) fn open_provided_item(app: &MainWindow) {
    let a = app.as_weak();
    app.global::<Callabler>().on_row_open_item_with_index(move |idx| {
        let app = a.upgrade().expect("Failed to upgrade app :(");
        if idx < 0 {
            return;
        }
        if let Some((_, full_path)) = get_row_parent_and_full_path(&app, idx as usize) {
            open_item_simple(&full_path.to_string_lossy());
        }
    });
}

pub(crate) fn open_provided_parent_item(app: &MainWindow) {
    let a = app.as_weak();
    app.global::<Callabler>().on_row_open_parent_item_with_index(move |idx| {
        let app = a.upgrade().expect("Failed to upgrade app :(");
        if idx < 0 {
            return;
        }
        let Some((parent_path, full_path)) = get_row_parent_and_full_path(&app, idx as usize) else {
            return;
        };
        if item_exists_or_symlink(&full_path) {
            reveal_in_file_manager(full_path, Some(parent_path));
        } else {
            open_item_simple(&parent_path.to_string_lossy());
        }
    });
}

#[cfg(windows)]
mod win_reveal {
    use std::ffi::c_void;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::ptr;
    use std::thread;
    use std::time::Duration;

    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const CLSCTX_LOCAL_SERVER: u32 = 0x4;
    const VT_DISPATCH: u16 = 9;
    const SW_RESTORE: i32 = 9;
    // SVSI_SELECT | SVSI_DESELECTOTHERS | SVSI_ENSUREVISIBLE | SVSI_FOCUSED
    const SVSI_REVEAL_FLAGS: u32 = 0x0000_0001 | 0x0000_0004 | 0x0000_0008 | 0x0000_0010;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    static CLSID_SHELL_WINDOWS: Guid = Guid {
        data1: 0x9BA0_5972,
        data2: 0xF6A8,
        data3: 0x11CF,
        data4: [0xA4, 0x42, 0x00, 0xA0, 0xC9, 0x0A, 0x8F, 0x39],
    };
    static IID_ISHELL_WINDOWS: Guid = Guid {
        data1: 0x85CB_6900,
        data2: 0x4D95,
        data3: 0x11CF,
        data4: [0x96, 0x0C, 0x00, 0x80, 0xC7, 0xF4, 0xEE, 0x85],
    };
    static IID_IENUM_VARIANT: Guid = Guid {
        data1: 0x0002_0404,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };
    static IID_ISERVICE_PROVIDER: Guid = Guid {
        data1: 0x6D51_40C1,
        data2: 0x7436,
        data3: 0x11CE,
        data4: [0x80, 0x34, 0x00, 0xAA, 0x00, 0x60, 0x09, 0xFA],
    };
    static SID_STOP_LEVEL_BROWSER: Guid = Guid {
        data1: 0x4C96_BE40,
        data2: 0x915C,
        data3: 0x11CF,
        data4: [0x99, 0xD3, 0x00, 0xAA, 0x00, 0x4A, 0xE8, 0x37],
    };
    static IID_ISHELL_BROWSER: Guid = Guid {
        data1: 0x0002_14E2,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };
    static IID_IFOLDER_VIEW: Guid = Guid {
        data1: 0xCDE7_25B0,
        data2: 0xCCC9,
        data3: 0x4519,
        data4: [0x91, 0x7E, 0x32, 0x5D, 0x72, 0xFA, 0xB4, 0xCE],
    };
    static IID_IPERSIST_FOLDER2: Guid = Guid {
        data1: 0x1AC3_D9F0,
        data2: 0x175C,
        data3: 0x11D1,
        data4: [0x95, 0xBE, 0x00, 0x60, 0x97, 0x97, 0xEA, 0x4F],
    };
    static IID_ISHELL_FOLDER: Guid = Guid {
        data1: 0x0002_14E6,
        data2: 0x0000,
        data3: 0x0000,
        data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
    };

    #[repr(C)]
    struct Variant {
        vt: u16,
        r1: u16,
        r2: u16,
        r3: u16,
        val: *mut c_void,
        pad: *mut c_void,
    }

    impl Variant {
        const fn empty() -> Self {
            Self {
                vt: 0,
                r1: 0,
                r2: 0,
                r3: 0,
                val: ptr::null_mut(),
                pad: ptr::null_mut(),
            }
        }
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(
            rclsid: *const Guid,
            p_unk_outer: *mut c_void,
            dw_cls_context: u32,
            riid: *const Guid,
            ppv: *mut *mut c_void,
        ) -> i32;
        fn CoTaskMemFree(pv: *mut c_void);
    }

    #[link(name = "oleaut32")]
    unsafe extern "system" {
        fn VariantClear(pvarg: *mut Variant) -> i32;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHParseDisplayName(
            psz_name: *const u16,
            pbc: *mut c_void,
            ppidl: *mut *mut c_void,
            sfgao_in: u32,
            psfgao_out: *mut u32,
        ) -> i32;
        fn ILCreateFromPathW(psz_path: *const u16) -> *mut c_void;
        fn ILClone(pidl: *const c_void) -> *mut c_void;
        fn ILRemoveLastID(pidl: *mut c_void) -> i32;
        fn ILFindLastID(pidl: *const c_void) -> *const c_void;
        fn ILFree(pidl: *mut c_void);
        fn SHOpenFolderAndSelectItems(
            pidl_folder: *const c_void,
            cidl: u32,
            apidl: *const *const c_void,
            dw_flags: u32,
        ) -> i32;
        fn SHGetPathFromIDListEx(pidl: *const c_void, psz_path: *mut u16, cch_path: u32, u_opts: u32) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetShortPathNameW(lpsz_long_path: *const u16, lpsz_short_path: *mut u16, cch_buffer: u32) -> u32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn IsIconic(hwnd: *mut c_void) -> i32;
        fn ShowWindow(hwnd: *mut c_void, n_cmd_show: i32) -> i32;
        fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
    }

    pub(crate) fn strip_extended_prefix(raw: &str) -> String {
        if let Some(rest) = raw.strip_prefix(r"\\?\UNC\") {
            format!(r"\\{rest}")
        } else if let Some(rest) = raw.strip_prefix(r"\\?\") {
            rest.to_string()
        } else {
            raw.to_string()
        }
    }

    pub(crate) fn normalize_windows_path_str(raw: &str) -> String {
        let stripped = strip_extended_prefix(raw).replace('/', "\\");
        let is_unc = stripped.starts_with(r"\\");
        let body = if is_unc { &stripped[2..] } else { stripped.as_str() };

        let mut collapsed = String::with_capacity(stripped.len());
        if is_unc {
            collapsed.push_str(r"\\");
        }
        let mut prev_sep = false;
        for ch in body.chars() {
            if ch == '\\' {
                if !prev_sep {
                    collapsed.push('\\');
                }
                prev_sep = true;
            } else {
                collapsed.push(ch);
                prev_sep = false;
            }
        }

        // Preserve drive root like "C:\" while stripping trailing backslash from regular paths
        while collapsed.len() > 3 && collapsed.ends_with('\\') {
            collapsed.pop();
        }
        collapsed
    }

    pub(crate) fn to_extended_windows_path(path: &Path) -> PathBuf {
        let norm = normalize_windows_path_str(&path.to_string_lossy());
        if let Some(unc_rest) = norm.strip_prefix(r"\\") {
            PathBuf::from(format!(r"\\?\UNC\{unc_rest}"))
        } else if norm.len() >= 2 && norm.as_bytes().get(1) == Some(&b':') {
            PathBuf::from(format!(r"\\?\{norm}"))
        } else {
            PathBuf::from(norm)
        }
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        Path::new(s).as_os_str().encode_wide().chain(std::iter::once(0)).collect()
    }

    fn try_get_short_path(path_str: &str) -> Option<String> {
        let extended = to_extended_windows_path(Path::new(path_str));
        let input_wide: Vec<u16> = extended.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        // SAFETY: Querying required buffer length with null output pointer is documented Win32 behavior.
        let required = unsafe { GetShortPathNameW(input_wide.as_ptr(), ptr::null_mut(), 0) };
        if required == 0 {
            return None;
        }
        let mut buf = vec![0u16; required as usize];
        // SAFETY: `buf` has length `required`, matching the size returned by `GetShortPathNameW`.
        let written = unsafe { GetShortPathNameW(input_wide.as_ptr(), buf.as_mut_ptr(), required) };
        if written == 0 || written >= required {
            return None;
        }
        let os = std::ffi::OsString::from_wide(&buf[..written as usize]);
        let short = normalize_windows_path_str(&os.to_string_lossy());
        if short.is_empty() { None } else { Some(short) }
    }

    /// Resolves canonical NTFS drive letter and filename casing without following symlink leaves.
    pub(crate) fn canonicalize_for_shell(path: &Path) -> String {
        let normalized = normalize_windows_path_str(&path.to_string_lossy());
        let norm_path = Path::new(&normalized);

        let is_symlink = std::fs::symlink_metadata(norm_path)
            .or_else(|_| std::fs::symlink_metadata(to_extended_windows_path(norm_path)))
            .is_ok_and(|m| m.file_type().is_symlink());

        if is_symlink {
            if let (Some(parent), Some(leaf)) = (norm_path.parent(), norm_path.file_name()) {
                let canon_parent = std::fs::canonicalize(parent)
                    .or_else(|_| std::fs::canonicalize(to_extended_windows_path(parent)))
                    .map(|p| normalize_windows_path_str(&p.to_string_lossy()))
                    .unwrap_or_else(|_| normalize_windows_path_str(&parent.to_string_lossy()));
                let leaf_str = leaf.to_string_lossy();
                // Look up exact on-disk casing in parent directory so Explorer matches reliably.
                let exact_leaf = std::fs::read_dir(&canon_parent)
                    .ok()
                    .and_then(|entries| {
                        entries.flatten().find_map(|e| {
                            let name = e.file_name().to_string_lossy().into_owned();
                            if name.eq_ignore_ascii_case(&leaf_str) { Some(name) } else { None }
                        })
                    })
                    .unwrap_or_else(|| leaf_str.into_owned());
                return normalize_windows_path_str(&PathBuf::from(canon_parent).join(exact_leaf).to_string_lossy());
            }
            return normalized;
        }

        if let Ok(canon) = std::fs::canonicalize(norm_path).or_else(|_| std::fs::canonicalize(to_extended_windows_path(norm_path))) {
            return normalize_windows_path_str(&canon.to_string_lossy());
        }

        normalized
    }

    /// Parses an absolute PIDL via `SHParseDisplayName` (bound canonical Shell PIDL),
    /// falling back to short path for >259-char paths and then `ILCreateFromPathW`.
    /// Returns `(pidl, free_with_co_task_mem)`.
    unsafe fn parse_shell_pidl(canonical_path: &str) -> Option<(*mut c_void, bool)> {
        let mut candidates = vec![canonical_path.to_string()];
        if canonical_path.len() >= 248
            && let Some(short) = try_get_short_path(canonical_path)
            && short != canonical_path
        {
            candidates.push(short);
        }

        for candidate in &candidates {
            let wide = to_wide_null(candidate);
            let mut pidl: *mut c_void = ptr::null_mut();
            // SAFETY: `wide` is NUL-terminated UTF-16 and `pidl` is a valid out pointer.
            let hr = unsafe { SHParseDisplayName(wide.as_ptr(), ptr::null_mut(), &raw mut pidl, 0, ptr::null_mut()) };
            if hr >= 0 && !pidl.is_null() {
                return Some((pidl, true));
            }
        }

        for candidate in &candidates {
            let wide = to_wide_null(candidate);
            // SAFETY: `wide` is NUL-terminated UTF-16.
            let pidl = unsafe { ILCreateFromPathW(wide.as_ptr()) };
            if !pidl.is_null() {
                return Some((pidl, false));
            }
        }

        None
    }

    unsafe fn com_vtable_fn(obj: *mut c_void, slot: usize) -> *const c_void {
        // SAFETY: COM objects have a pointer to their vtable array as their first field.
        let vtable = unsafe { *(obj.cast::<*const *const c_void>()) };
        // SAFETY: Caller supplies a verified COM vtable slot index for the queried interface.
        unsafe { *vtable.add(slot) }
    }

    unsafe fn com_release(obj: *mut c_void) {
        if obj.is_null() {
            return;
        }
        // SAFETY: Slot 2 on every COM interface is `IUnknown::Release`.
        let release: unsafe extern "system" fn(*mut c_void) -> u32 = unsafe { std::mem::transmute(com_vtable_fn(obj, 2)) };
        unsafe {
            release(obj);
        }
    }

    unsafe fn com_query_interface(obj: *mut c_void, iid: &Guid) -> *mut c_void {
        if obj.is_null() {
            return ptr::null_mut();
        }
        let mut out: *mut c_void = ptr::null_mut();
        // SAFETY: Slot 0 on every COM interface is `IUnknown::QueryInterface`.
        let qi: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32 =
            unsafe { std::mem::transmute(com_vtable_fn(obj, 0)) };
        let hr = unsafe { qi(obj, iid, &raw mut out) };
        if hr >= 0 { out } else { ptr::null_mut() }
    }

    /// Finds an open Windows Explorer tab/window showing `expected_parent` (matching by real
    /// filesystem path regardless of Desktop / Quick Access / Known Folder namespace), parses
    /// `leaf_name` inside that view's own `IShellFolder`, and forces highlight + focus + scroll-into-view.
    unsafe fn reinforce_explorer_selection(expected_parent: &str, leaf_name: &str) -> bool {
        let mut sw: *mut c_void = ptr::null_mut();
        // SAFETY: COM is initialized on this STA thread; all GUIDs and output pointers are valid.
        let hr = unsafe {
            CoCreateInstance(
                &raw const CLSID_SHELL_WINDOWS,
                ptr::null_mut(),
                CLSCTX_LOCAL_SERVER,
                &raw const IID_ISHELL_WINDOWS,
                &raw mut sw,
            )
        };
        if hr < 0 || sw.is_null() {
            return false;
        }

        let mut unk_enum: *mut c_void = ptr::null_mut();
        // SAFETY: Slot 9 on `IShellWindows` is `_NewEnum`.
        let new_enum: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 =
            unsafe { std::mem::transmute(com_vtable_fn(sw, 9)) };
        let hr_enum = unsafe { new_enum(sw, &raw mut unk_enum) };
        if hr_enum < 0 || unk_enum.is_null() {
            unsafe { com_release(sw) };
            return false;
        }

        let enum_var = unsafe { com_query_interface(unk_enum, &IID_IENUM_VARIANT) };
        unsafe { com_release(unk_enum) };
        if enum_var.is_null() {
            unsafe { com_release(sw) };
            return false;
        }

        // SAFETY: Slot 3 on `IEnumVARIANT` is `Next(celt, rgvar, pceltFetched)`.
        let next_fn: unsafe extern "system" fn(*mut c_void, u32, *mut Variant, *mut u32) -> i32 =
            unsafe { std::mem::transmute(com_vtable_fn(enum_var, 3)) };

        let expected_norm = normalize_windows_path_str(expected_parent);
        let leaf_wide = to_wide_null(leaf_name);
        let mut matched_and_selected = false;

        loop {
            let mut var = Variant::empty();
            let mut fetched: u32 = 0;
            // SAFETY: `var` and `fetched` are valid stack pointers for `IEnumVARIANT::Next`.
            let hr_next = unsafe { next_fn(enum_var, 1, &raw mut var, &raw mut fetched) };
            if hr_next != 0 || fetched == 0 {
                unsafe { VariantClear(&raw mut var) };
                break;
            }

            if var.vt == VT_DISPATCH && !var.val.is_null() {
                let sp = unsafe { com_query_interface(var.val, &IID_ISERVICE_PROVIDER) };
                if !sp.is_null() {
                    let mut sb: *mut c_void = ptr::null_mut();
                    // SAFETY: Slot 3 on `IServiceProvider` is `QueryService`.
                    let qs: unsafe extern "system" fn(*mut c_void, *const Guid, *const Guid, *mut *mut c_void) -> i32 =
                        unsafe { std::mem::transmute(com_vtable_fn(sp, 3)) };
                    if unsafe { qs(sp, &raw const SID_STOP_LEVEL_BROWSER, &raw const IID_ISHELL_BROWSER, &raw mut sb) } >= 0 && !sb.is_null() {
                        let mut hwnd: *mut c_void = ptr::null_mut();
                        // SAFETY: Slot 3 on `IShellBrowser` (`IOleWindow`) is `GetWindow`.
                        let get_hwnd: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 =
                            unsafe { std::mem::transmute(com_vtable_fn(sb, 3)) };
                        let _ = unsafe { get_hwnd(sb, &raw mut hwnd) };

                        let mut sv: *mut c_void = ptr::null_mut();
                        // SAFETY: Slot 15 on `IShellBrowser` is `QueryActiveShellView`.
                        let qsv: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 =
                            unsafe { std::mem::transmute(com_vtable_fn(sb, 15)) };
                        if unsafe { qsv(sb, &raw mut sv) } >= 0 && !sv.is_null() {
                            let fv = unsafe { com_query_interface(sv, &IID_IFOLDER_VIEW) };
                            if !fv.is_null() {
                                // SAFETY: Slot 5 on `IFolderView` is `GetFolder(riid, ppv)`.
                                let get_folder: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32 =
                                    unsafe { std::mem::transmute(com_vtable_fn(fv, 5)) };

                                let mut pf2: *mut c_void = ptr::null_mut();
                                let folder_matches = if unsafe { get_folder(fv, &raw const IID_IPERSIST_FOLDER2, &raw mut pf2) } >= 0 && !pf2.is_null() {
                                    let mut folder_pidl: *mut c_void = ptr::null_mut();
                                    // SAFETY: Slot 5 on `IPersistFolder2` is `GetCurFolder`.
                                    let get_cur: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32 =
                                        unsafe { std::mem::transmute(com_vtable_fn(pf2, 5)) };
                                    let mut is_match = false;
                                    if unsafe { get_cur(pf2, &raw mut folder_pidl) } >= 0 && !folder_pidl.is_null() {
                                        let mut path_buf = vec![0u16; 4096];
                                        // SAFETY: `path_buf` has capacity 4096 u16s and `folder_pidl` is valid.
                                        if unsafe { SHGetPathFromIDListEx(folder_pidl, path_buf.as_mut_ptr(), 4096, 0) } != 0 {
                                            let end = path_buf.iter().position(|&c| c == 0).unwrap_or(path_buf.len());
                                            let win_path = normalize_windows_path_str(&std::ffi::OsString::from_wide(&path_buf[..end]).to_string_lossy());
                                            is_match = win_path.eq_ignore_ascii_case(&expected_norm);
                                        }
                                        unsafe { ILFree(folder_pidl) };
                                    }
                                    unsafe { com_release(pf2) };
                                    is_match
                                } else {
                                    false
                                };

                                if folder_matches {
                                    let mut sf: *mut c_void = ptr::null_mut();
                                    if unsafe { get_folder(fv, &raw const IID_ISHELL_FOLDER, &raw mut sf) } >= 0 && !sf.is_null() {
                                        let mut child_pidl: *mut c_void = ptr::null_mut();
                                        // SAFETY: Slot 3 on `IShellFolder` is `ParseDisplayName`.
                                        let parse_dn: unsafe extern "system" fn(
                                            *mut c_void,
                                            *mut c_void,
                                            *mut c_void,
                                            *const u16,
                                            *mut u32,
                                            *mut *mut c_void,
                                            *mut u32,
                                        ) -> i32 = unsafe { std::mem::transmute(com_vtable_fn(sf, 3)) };
                                        let hr_parse = unsafe {
                                            parse_dn(
                                                sf,
                                                ptr::null_mut(),
                                                ptr::null_mut(),
                                                leaf_wide.as_ptr(),
                                                ptr::null_mut(),
                                                &raw mut child_pidl,
                                                ptr::null_mut(),
                                            )
                                        };
                                        if hr_parse >= 0 && !child_pidl.is_null() {
                                            // SAFETY: Slot 14 on `IShellView` is `SelectItem(pidlItem, uFlags)`.
                                            let select_item: unsafe extern "system" fn(*mut c_void, *const c_void, u32) -> i32 =
                                                unsafe { std::mem::transmute(com_vtable_fn(sv, 14)) };
                                            let hr_sel = unsafe { select_item(sv, child_pidl, SVSI_REVEAL_FLAGS) };
                                            unsafe { CoTaskMemFree(child_pidl) };
                                            if hr_sel >= 0 {
                                                matched_and_selected = true;
                                                if !hwnd.is_null() {
                                                    // SAFETY: `hwnd` came from `IShellBrowser::GetWindow`.
                                                    unsafe {
                                                        if IsIconic(hwnd) != 0 {
                                                            ShowWindow(hwnd, SW_RESTORE);
                                                        }
                                                        SetForegroundWindow(hwnd);
                                                    }
                                                }
                                            }
                                        }
                                        unsafe { com_release(sf) };
                                    }
                                }
                                unsafe { com_release(fv) };
                            }
                            unsafe { com_release(sv) };
                        }
                        unsafe { com_release(sb) };
                    }
                    unsafe { com_release(sp) };
                }
            }

            // SAFETY: `var` was populated by `IEnumVARIANT::Next`.
            unsafe { VariantClear(&raw mut var) };
            if matched_and_selected {
                break;
            }
        }

        unsafe {
            com_release(enum_var);
            com_release(sw);
        }
        matched_and_selected
    }

    pub(crate) fn reveal_item_in_explorer(path: &Path) -> bool {
        let canonical = canonicalize_for_shell(path);
        let canonical_path = Path::new(&canonical);
        let parent_dir = canonical_path.parent().map(|p| normalize_windows_path_str(&p.to_string_lossy()));
        let leaf_name = canonical_path.file_name().map(|n| n.to_string_lossy().into_owned());

        // SAFETY: Initializing STA COM on our dedicated worker thread.
        let hr_com = unsafe { CoInitializeEx(ptr::null_mut(), COINIT_APARTMENTTHREADED) };
        let com_inited = hr_com >= 0;

        // Phase 1: Use SHParseDisplayName + explicit (parent_pidl, cidl=1, &child_pidl)
        // which properly highlights BOTH files and folders (unlike cidl=0 on folders) and
        // activates the matching tab on Windows 11 File Explorer.
        let mut opened = unsafe {
            if let Some((full_pidl, use_cotask)) = parse_shell_pidl(&canonical) {
                let parent_pidl = ILClone(full_pidl);
                let hr = if !parent_pidl.is_null() && ILRemoveLastID(parent_pidl) != 0 {
                    let child_pidl = ILFindLastID(full_pidl);
                    let hr_pair = if child_pidl.is_null() {
                        -1
                    } else {
                        SHOpenFolderAndSelectItems(parent_pidl, 1, &raw const child_pidl, 0)
                    };
                    if hr_pair >= 0 {
                        hr_pair
                    } else {
                        SHOpenFolderAndSelectItems(full_pidl, 0, ptr::null(), 0)
                    }
                } else {
                    SHOpenFolderAndSelectItems(full_pidl, 0, ptr::null(), 0)
                };

                if !parent_pidl.is_null() {
                    ILFree(parent_pidl);
                }
                if use_cotask {
                    CoTaskMemFree(full_pidl);
                } else {
                    ILFree(full_pidl);
                }
                hr >= 0
            } else {
                false
            }
        };

        // Phase 2: Fallback to explorer.exe /select,"<path>".
        // Convert to 8.3 short path when the path contains commas or exceeds MAX_PATH so
        // explorer.exe's comma-based CLI argument parser never drops selection.
        if !opened {
            let cli_path = if canonical.contains(',') || canonical.len() >= 248 {
                try_get_short_path(&canonical).unwrap_or_else(|| canonical.clone())
            } else {
                canonical.clone()
            };
            let arg = format!("/select,\"{cli_path}\"");
            opened = Command::new("explorer.exe").raw_arg(arg).spawn().is_ok();
        }

        // Phase 3: Windows 11 large-folder & Known-Folder (Desktop/Downloads/Pictures) reinforcement.
        // Explorer's async view population often finishes ~150-500ms after opening a big folder and
        // drops the initial highlight/scroll position. Explicitly calling IShellView::SelectItem
        // with SVSI_SELECT | SVSI_DESELECTOTHERS | SVSI_ENSUREVISIBLE | SVSI_FOCUSED guarantees the
        // exact item is highlighted and scrolled right into view without ever opening a 2nd window.
        if opened
            && com_inited
            && let (Some(parent), Some(leaf)) = (parent_dir.as_deref(), leaf_name.as_deref())
            && !parent.is_empty()
            && !leaf.is_empty()
        {
            for delay_ms in [180u64, 380u64] {
                thread::sleep(Duration::from_millis(delay_ms));
                // SAFETY: COM is initialized on this STA thread and all interfaces are properly released.
                if unsafe { reinforce_explorer_selection(parent, leaf) } {
                    break;
                }
            }
        }

        if com_inited {
            // SAFETY: Matches the successful `CoInitializeEx` call above.
            unsafe {
                CoUninitialize();
            }
        }

        opened
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::path::Path;

    use super::win_reveal::{canonicalize_for_shell, normalize_windows_path_str, strip_extended_prefix, to_extended_windows_path};

    #[test]
    fn test_strip_extended_prefix() {
        assert_eq!(strip_extended_prefix(r"\\?\D:\Photos\a.jpg"), r"D:\Photos\a.jpg");
        assert_eq!(strip_extended_prefix(r"\\?\UNC\server\share\a.jpg"), r"\\server\share\a.jpg");
        assert_eq!(strip_extended_prefix(r"D:\Photos\a.jpg"), r"D:\Photos\a.jpg");
    }

    #[test]
    fn test_normalize_windows_path_collapses_slashes_and_trailing() {
        assert_eq!(normalize_windows_path_str(r"D:/Photos//2026\\img, 1.jpg"), r"D:\Photos\2026\img, 1.jpg");
        assert_eq!(normalize_windows_path_str(r"D:\Photos\"), r"D:\Photos");
        assert_eq!(normalize_windows_path_str(r"C:\"), r"C:\");
        assert_eq!(normalize_windows_path_str(r"\\server\share\\dir\"), r"\\server\share\dir");
    }

    #[test]
    fn test_to_extended_windows_path() {
        assert_eq!(to_extended_windows_path(Path::new(r"D:/a//b.txt")), Path::new(r"\\?\D:\a\b.txt"));
        assert_eq!(to_extended_windows_path(Path::new(r"\\srv\shr\a.txt")), Path::new(r"\\?\UNC\srv\shr\a.txt"));
    }

    #[test]
    fn test_canonicalize_for_shell_real_file_with_comma_and_chinese() {
        let dir = std::env::temp_dir().join(format!("cokepie_opener_unit_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("测试文件, 带逗号 (1).txt");
        std::fs::write(&file, b"ok").expect("create temp file");

        let messy = format!("{}//{}", dir.to_string_lossy().replace('\\', "/").to_lowercase(), "测试文件, 带逗号 (1).txt");
        let canon = canonicalize_for_shell(Path::new(&messy));
        assert!(!canon.starts_with(r"\\?\"));
        assert!(!canon.contains('/'));
        assert!(!canon.contains(r"\\"));
        assert!(canon.ends_with(r"\测试文件, 带逗号 (1).txt"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
