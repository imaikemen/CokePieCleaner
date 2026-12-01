use std::path::{Path, PathBuf};

use log::error;
use slint::{ComponentHandle, Model};

use crate::{Callabler, GuiState, MainWindow};

pub(crate) fn connect_on_open_item(app: &MainWindow) {
    app.global::<Callabler>().on_open_item(move |path| {
        open_item_simple(path.as_str());
    });
    app.global::<Callabler>().on_open_parent(move |path| {
        let target = Path::new(path.as_str());
        let parent = target.parent().map(|p| p.to_path_buf());
        if target.exists() {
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

fn get_row_parent_and_full_path(app: &MainWindow, id: usize) -> (PathBuf, PathBuf) {
    let active_tab = app.global::<GuiState>().get_active_tab();
    let model = active_tab.get_tool_model(app);
    let model_data = model
        .row_data(id)
        .unwrap_or_else(|| panic!("Failed to get row data with id {id}, with model {} items", model.row_count()));

    let path_idx = active_tab.get_str_path_idx();
    let name_idx = active_tab.get_str_name_idx();

    let parent_str = model_data
        .val_str
        .iter()
        .nth(path_idx)
        .unwrap_or_else(|| panic!("Cannot find path at index {path_idx}, active tab - {active_tab:?}"))
        .to_string();
    let name_str = model_data
        .val_str
        .iter()
        .nth(name_idx)
        .unwrap_or_else(|| panic!("Cannot find name at index {name_idx}, active tab - {active_tab:?}"))
        .to_string();

    let parent = PathBuf::from(&parent_str);
    let full = parent.join(&name_str);
    (parent, full)
}

pub(crate) fn open_provided_item(app: &MainWindow) {
    let a = app.as_weak();
    app.global::<Callabler>().on_row_open_item_with_index(move |idx| {
        let app = a.upgrade().expect("Failed to upgrade app :(");
        let (_, full_path) = get_row_parent_and_full_path(&app, idx as usize);
        open_item_simple(&full_path.to_string_lossy());
    });
}

pub(crate) fn open_provided_parent_item(app: &MainWindow) {
    let a = app.as_weak();
    app.global::<Callabler>().on_row_open_parent_item_with_index(move |idx| {
        let app = a.upgrade().expect("Failed to upgrade app :(");
        let (parent_path, full_path) = get_row_parent_and_full_path(&app, idx as usize);
        if full_path.exists() {
            reveal_in_file_manager(full_path, Some(parent_path));
        } else {
            open_item_simple(&parent_path.to_string_lossy());
        }
    });
}

#[cfg(windows)]
mod win_reveal {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::Command;
    use std::ptr;

    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const COINIT_DISABLE_OLE1DDE: u32 = 0x4;

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> i32;
        fn CoUninitialize();
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn ILCreateFromPathW(psz_path: *const u16) -> *mut c_void;
        fn SHOpenFolderAndSelectItems(pidl_folder: *const c_void, cidl: u32, apidl: *const *const c_void, dw_flags: u32) -> i32;
        fn ILFree(pidl: *mut c_void);
    }

    pub(crate) fn reveal_item_in_explorer(path: &Path) -> bool {
        let normalized = path.to_string_lossy().replace('/', "\\");
        let wide: Vec<u16> = Path::new(&normalized).as_os_str().encode_wide().chain(std::iter::once(0)).collect();

        let hr_com = unsafe { CoInitializeEx(ptr::null_mut(), COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        let com_inited = hr_com >= 0;

        let ok = unsafe {
            let pidl = ILCreateFromPathW(wide.as_ptr());
            if pidl.is_null() {
                false
            } else {
                let hr = SHOpenFolderAndSelectItems(pidl, 0, ptr::null(), 0);
                ILFree(pidl);
                hr >= 0
            }
        };

        if com_inited {
            unsafe {
                CoUninitialize();
            }
        }

        if ok {
            return true;
        }

        // Fallback to explorer.exe /select,"<path>"
        let arg = format!("/select,\"{normalized}\"");
        Command::new("explorer.exe").raw_arg(arg).spawn().is_ok()
    }
}
