use std::cell::RefCell;
use std::collections::HashMap;
use std::fs::metadata;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::thread;

use czkawka_core::common::image::{ImgResizeOptions, check_if_can_display_image, get_dynamic_image_from_path};
use czkawka_core::re_exported::FirFilterType;
use slint::{ComponentHandle, Model, SharedPixelBuffer};

use crate::common::{StrDataSimilarVideos, StrDataVideoOptimizer};
use crate::{ActiveTab, Callabler, GuiState, MainWindow, SingleMainListModel};

const MAX_AUTO_PRELOAD_THUMBNAILS: usize = 800;
const MAX_CACHE_ENTRIES: usize = 1600;
const THUMB_MAX_EDGE: u32 = 220;
const BATCH_SIZE: usize = 6;

static THUMB_GENERATIONS: LazyLock<Mutex<HashMap<ActiveTab, u64>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

thread_local! {
    static THUMBNAIL_CACHE: RefCell<HashMap<String, slint::Image>> = RefCell::new(HashMap::new());
}

fn next_generation(tab: ActiveTab) -> u64 {
    let mut map = THUMB_GENERATIONS.lock().expect("THUMB_GENERATIONS mutex poisoned");
    let entry = map.entry(tab).or_insert(0);
    *entry = entry.wrapping_add(1);
    *entry
}

fn current_generation(tab: ActiveTab) -> u64 {
    THUMB_GENERATIONS
        .lock()
        .expect("THUMB_GENERATIONS mutex poisoned")
        .get(&tab)
        .copied()
        .unwrap_or(0)
}

fn get_cached_thumbnail(path: &str) -> Option<slint::Image> {
    THUMBNAIL_CACHE.with(|cache| cache.borrow().get(path).cloned())
}

fn insert_cached_thumbnail(path: String, img: slint::Image) {
    THUMBNAIL_CACHE.with(|cache| {
        let mut map = cache.borrow_mut();
        if map.len() >= MAX_CACHE_ENTRIES {
            let remove_count = map.len() / 2;
            let keys: Vec<String> = map.keys().take(remove_count).cloned().collect();
            for k in keys {
                map.remove(&k);
            }
        }
        map.insert(path, img);
    });
}

pub(crate) fn compute_file_badge(active_tab: ActiveTab, file_name: &str) -> String {
    if active_tab == ActiveTab::EmptyFolders {
        return "DIR".to_string();
    }
    if active_tab == ActiveTab::InvalidSymlinks {
        return "LINK".to_string();
    }
    if let Some(ext) = Path::new(file_name).extension().and_then(|e| e.to_str()) {
        let upper = ext.trim().to_ascii_uppercase();
        if !upper.is_empty() {
            return upper.chars().take(5).collect();
        }
    }
    "FILE".to_string()
}

pub(crate) fn is_shell_thumbnail_candidate(path: &str) -> bool {
    let Some(ext) = Path::new(path).extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "jpg"
            | "jpeg"
            | "png"
            | "webp"
            | "bmp"
            | "gif"
            | "tif"
            | "tiff"
            | "ico"
            | "qoi"
            | "heic"
            | "heif"
            | "avif"
            | "jxl"
            | "psd"
            | "svg"
            | "cr2"
            | "cr3"
            | "nef"
            | "arw"
            | "dng"
            | "orf"
            | "rw2"
            | "raf"
            | "mov"
            | "mp4"
            | "m4v"
            | "mkv"
            | "avi"
            | "wmv"
            | "flv"
            | "webm"
            | "3gp"
            | "ts"
            | "mts"
            | "m2ts"
            | "mpg"
            | "mpeg"
            | "rmvb"
            | "vob"
            | "asf"
            | "f4v"
            | "pdf"
    )
}

fn is_video_or_special_ext(path: &str) -> bool {
    let Some(ext) = Path::new(path).extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "heic"
            | "heif"
            | "avif"
            | "psd"
            | "svg"
            | "cr2"
            | "cr3"
            | "nef"
            | "arw"
            | "dng"
            | "orf"
            | "rw2"
            | "raf"
            | "mov"
            | "mp4"
            | "m4v"
            | "mkv"
            | "avi"
            | "wmv"
            | "flv"
            | "webm"
            | "3gp"
            | "ts"
            | "mts"
            | "m2ts"
            | "mpg"
            | "mpeg"
            | "rmvb"
            | "vob"
            | "asf"
            | "f4v"
            | "pdf"
    )
}

fn extract_row_preview_and_badge(active_tab: ActiveTab, row: &SingleMainListModel) -> Option<(String, String)> {
    if row.header_row && !row.filled_header_row {
        return None;
    }
    let val_str = &row.val_str;
    let name_idx = active_tab.get_str_name_idx();
    let path_idx = active_tab.get_str_path_idx();
    if name_idx >= val_str.row_count() || path_idx >= val_str.row_count() {
        return None;
    }

    let file_name = val_str.row_data(name_idx)?.to_string();
    let parent_path = val_str.row_data(path_idx)?.to_string();
    if file_name.is_empty() && parent_path.is_empty() {
        return None;
    }

    let badge = compute_file_badge(active_tab, &file_name);

    let file_full_path = PathBuf::from(&parent_path).join(&file_name).to_string_lossy().to_string();

    let preview_path = match active_tab {
        ActiveTab::SimilarVideos => {
            let p_idx = StrDataSimilarVideos::PreviewPath as usize;
            let cache_thumb = if p_idx < val_str.row_count() {
                val_str.row_data(p_idx).map(|s| s.to_string()).unwrap_or_default()
            } else {
                String::new()
            };
            if !cache_thumb.is_empty() && metadata(&cache_thumb).is_ok_and(|m| m.is_file() && m.len() > 0) {
                cache_thumb
            } else {
                file_full_path
            }
        }
        ActiveTab::VideoOptimizer => {
            let p_idx = StrDataVideoOptimizer::PreviewPath as usize;
            let cache_thumb = if p_idx < val_str.row_count() {
                val_str.row_data(p_idx).map(|s| s.to_string()).unwrap_or_default()
            } else {
                String::new()
            };
            if !cache_thumb.is_empty() && metadata(&cache_thumb).is_ok_and(|m| m.is_file() && m.len() > 0) {
                cache_thumb
            } else {
                file_full_path
            }
        }
        _ => file_full_path,
    };

    Some((preview_path, badge))
}

fn can_load_thumbnail(path: &str) -> bool {
    if path.is_empty() {
        return false;
    }
    let supported = check_if_can_display_image(path) || (cfg!(windows) && is_shell_thumbnail_candidate(path));
    if !supported {
        return false;
    }
    metadata(path).is_ok_and(|m| m.is_file() && m.len() > 0)
}

pub(crate) fn load_any_preview_rgba(path: &str, max_edge: u32) -> Option<(Vec<u8>, u32, u32)> {
    // For videos, HEIC, RAW, PDF etc., go straight to Windows native Shell thumbnail extractor
    if cfg!(windows) && is_video_or_special_ext(path) {
        #[cfg(windows)]
        if let Some(res) = win_shell_thumb::extract_shell_thumbnail(path, max_edge) {
            return Some(res);
        }
    }

    if check_if_can_display_image(path)
        && let Ok(img) = get_dynamic_image_from_path(
            path,
            Some(ImgResizeOptions {
                max_width: max_edge,
                max_height: max_edge,
                filter: FirFilterType::Bilinear,
            }),
        )
    {
        let rgba = img.image.into_rgba8();
        let (w, h) = (rgba.width(), rgba.height());
        return Some((rgba.into_raw(), w, h));
    }

    #[cfg(windows)]
    if is_shell_thumbnail_candidate(path) {
        return win_shell_thumb::extract_shell_thumbnail(path, max_edge);
    }

    None
}

pub(crate) fn start_loading_thumbnails_for_tab(app: &MainWindow, active_tab: ActiveTab) {
    if matches!(active_tab, ActiveTab::Settings | ActiveTab::About) {
        return;
    }

    let generation = next_generation(active_tab);
    let model = active_tab.get_tool_model(app);
    let row_count = model.row_count();
    if row_count == 0 {
        return;
    }

    let mut pending: Vec<(usize, String)> = Vec::new();

    for idx in 0..row_count {
        let Some(mut row) = model.row_data(idx) else {
            continue;
        };
        let Some((preview_path, badge)) = extract_row_preview_and_badge(active_tab, &row) else {
            continue;
        };

        let mut modified = false;
        if row.file_badge.as_str() != badge {
            row.file_badge = badge.into();
            modified = true;
        }

        if !row.has_thumbnail && !preview_path.is_empty() {
            if let Some(cached_img) = get_cached_thumbnail(&preview_path) {
                row.thumbnail = cached_img;
                row.has_thumbnail = true;
                modified = true;
            } else if pending.len() < MAX_AUTO_PRELOAD_THUMBNAILS && can_load_thumbnail(&preview_path) {
                pending.push((idx, preview_path));
            }
        }

        if modified {
            model.set_row_data(idx, row);
        }
    }

    if pending.is_empty() {
        return;
    }

    let weak = app.as_weak();
    let _ = thread::Builder::new().name("krokiet-thumbs".to_string()).spawn(move || {
        let mut batch: Vec<(usize, String, Vec<u8>, u32, u32)> = Vec::with_capacity(BATCH_SIZE);

        for (idx, path) in pending {
            if current_generation(active_tab) != generation {
                return;
            }

            if let Some((bytes, w, h)) = load_any_preview_rgba(&path, THUMB_MAX_EDGE) {
                batch.push((idx, path, bytes, w, h));
            }

            if batch.len() >= BATCH_SIZE {
                let to_send = std::mem::take(&mut batch);
                let weak_clone = weak.clone();
                let _ = weak_clone.upgrade_in_event_loop(move |app| {
                    apply_thumbnail_batch(&app, active_tab, generation, to_send);
                });
            }
        }

        if !batch.is_empty() && current_generation(active_tab) == generation {
            let _ = weak.upgrade_in_event_loop(move |app| {
                apply_thumbnail_batch(&app, active_tab, generation, batch);
            });
        }
    });
}

fn apply_thumbnail_batch(app: &MainWindow, active_tab: ActiveTab, generation: u64, batch: Vec<(usize, String, Vec<u8>, u32, u32)>) {
    if current_generation(active_tab) != generation {
        return;
    }
    let model = active_tab.get_tool_model(app);
    let row_count = model.row_count();

    for (idx, path, bytes, w, h) in batch {
        let buffer = SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&bytes, w, h);
        let slint_img = slint::Image::from_rgba8(buffer);
        insert_cached_thumbnail(path.clone(), slint_img.clone());

        if idx >= row_count {
            continue;
        }
        let Some(mut row) = model.row_data(idx) else {
            continue;
        };
        if let Some((current_path, _)) = extract_row_preview_and_badge(active_tab, &row)
            && current_path == path
        {
            row.thumbnail = slint_img;
            row.has_thumbnail = true;
            model.set_row_data(idx, row);
        }
    }
}

pub(crate) fn connect_thumbnail_requests(app: &MainWindow) {
    let weak = app.as_weak();
    app.global::<Callabler>().on_request_row_thumbnail(move |idx| {
        if idx < 0 {
            return;
        }
        let app = weak.upgrade().expect("MainWindow dropped");
        let active_tab = app.global::<GuiState>().get_active_tab();
        if matches!(active_tab, ActiveTab::Settings | ActiveTab::About) {
            return;
        }

        let model = active_tab.get_tool_model(&app);
        let row_idx = idx as usize;
        if row_idx >= model.row_count() {
            return;
        }
        let Some(mut row) = model.row_data(row_idx) else {
            return;
        };
        if row.has_thumbnail {
            return;
        }
        let Some((preview_path, badge)) = extract_row_preview_and_badge(active_tab, &row) else {
            return;
        };

        if row.file_badge.as_str() != badge {
            row.file_badge = badge.into();
            model.set_row_data(row_idx, row.clone());
        }

        if let Some(cached_img) = get_cached_thumbnail(&preview_path) {
            row.thumbnail = cached_img;
            row.has_thumbnail = true;
            model.set_row_data(row_idx, row);
            return;
        }

        if !can_load_thumbnail(&preview_path) {
            return;
        }

        let generation = current_generation(active_tab);
        let weak_bg = app.as_weak();
        let _ = thread::Builder::new().name("krokiet-thumb-ondemand".to_string()).spawn(move || {
            if let Some((bytes, w, h)) = load_any_preview_rgba(&preview_path, THUMB_MAX_EDGE) {
                let _ = weak_bg.upgrade_in_event_loop(move |app| {
                    apply_thumbnail_batch(&app, active_tab, generation, vec![(row_idx, preview_path, bytes, w, h)]);
                });
            }
        });
    });
}

#[cfg(windows)]
mod win_shell_thumb {
    use std::cell::Cell;
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;
    use std::ptr;

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    // IID_IShellItemImageFactory = {bcc18b79-ba16-442f-80c4-8a59c30c463b}
    const IID_ISHELL_ITEM_IMAGE_FACTORY: Guid = Guid {
        data1: 0xbcc1_8b79,
        data2: 0xba16,
        data3: 0x442f,
        data4: [0x80, 0xc4, 0x8a, 0x59, 0xc3, 0x0c, 0x46, 0x3b],
    };

    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const COINIT_DISABLE_OLE1DDE: u32 = 0x4;
    const SIIGBF_BIGGERSIZEOK: u32 = 0x01;
    const SIIGBF_THUMBNAILONLY: u32 = 0x08;
    const DIB_RGB_COLORS: u32 = 0;

    #[repr(C)]
    #[derive(Copy, Clone)]
    struct Size {
        cx: i32,
        cy: i32,
    }

    #[repr(C)]
    struct Bitmap {
        bm_type: i32,
        bm_width: i32,
        bm_height: i32,
        bm_width_bytes: i32,
        bm_planes: u16,
        bm_bits_pixel: u16,
        bm_bits: *mut c_void,
    }

    #[repr(C)]
    struct BitmapInfoHeader {
        bi_size: u32,
        bi_width: i32,
        bi_height: i32,
        bi_planes: u16,
        bi_bit_count: u16,
        bi_compression: u32,
        bi_size_image: u32,
        bi_x_pels_per_meter: i32,
        bi_y_pels_per_meter: i32,
        bi_clr_used: u32,
        bi_clr_important: u32,
    }

    #[repr(C)]
    struct BitmapInfo {
        bmi_header: BitmapInfoHeader,
        bmi_colors: [u32; 1],
    }

    #[repr(C)]
    struct IShellItemImageFactoryVtbl {
        query_interface: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32,
        add_ref: unsafe extern "system" fn(*mut c_void) -> u32,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        get_image: unsafe extern "system" fn(*mut c_void, Size, u32, *mut *mut c_void) -> i32,
    }

    #[repr(C)]
    struct IShellItemImageFactory {
        lp_vtbl: *const IShellItemImageFactoryVtbl,
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(pv_reserved: *mut c_void, dw_co_init: u32) -> i32;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHCreateItemFromParsingName(psz_path: *const u16, pbc: *mut c_void, riid: *const Guid, ppv: *mut *mut c_void) -> i32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetDC(hwnd: *mut c_void) -> *mut c_void;
        fn ReleaseDC(hwnd: *mut c_void, hdc: *mut c_void) -> i32;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn GetObjectW(h: *mut c_void, c: i32, pv: *mut c_void) -> i32;
        fn GetDIBits(
            hdc: *mut c_void,
            hbm: *mut c_void,
            start: u32,
            c_lines: u32,
            lpv_bits: *mut c_void,
            lpbmi: *mut BitmapInfo,
            usage: u32,
        ) -> i32;
        fn DeleteObject(ho: *mut c_void) -> i32;
    }

    thread_local! {
        static COM_INIT_DONE: Cell<bool> = const { Cell::new(false) };
    }

    fn ensure_com_initialized() {
        COM_INIT_DONE.with(|done| {
            if !done.get() {
                unsafe {
                    let _ = CoInitializeEx(ptr::null_mut(), COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
                }
                done.set(true);
            }
        });
    }

    pub(crate) fn extract_shell_thumbnail(path: &str, max_edge: u32) -> Option<(Vec<u8>, u32, u32)> {
        ensure_com_initialized();

        // Normalize forward slashes to Windows backslashes for SHCreateItemFromParsingName
        let normalized = path.replace('/', "\\");
        let wide: Vec<u16> = Path::new(&normalized).as_os_str().encode_wide().chain(std::iter::once(0)).collect();

        let mut factory_ptr: *mut c_void = ptr::null_mut();
        let hr = unsafe { SHCreateItemFromParsingName(wide.as_ptr(), ptr::null_mut(), &IID_ISHELL_ITEM_IMAGE_FACTORY, &mut factory_ptr) };
        if hr < 0 || factory_ptr.is_null() {
            return None;
        }

        let factory = factory_ptr as *mut IShellItemImageFactory;
        let sz = Size {
            cx: max_edge as i32,
            cy: max_edge as i32,
        };

        let mut hbm: *mut c_void = ptr::null_mut();
        let hr_img = unsafe {
            let vtbl = (*factory).lp_vtbl;
            let mut r = ((*vtbl).get_image)(factory_ptr, sz, SIIGBF_THUMBNAILONLY | SIIGBF_BIGGERSIZEOK, &mut hbm);
            if r < 0 || hbm.is_null() {
                r = ((*vtbl).get_image)(factory_ptr, sz, SIIGBF_THUMBNAILONLY, &mut hbm);
            }
            ((*vtbl).release)(factory_ptr);
            r
        };

        if hr_img < 0 || hbm.is_null() {
            return None;
        }

        let result = hbitmap_to_rgba(hbm);
        unsafe {
            DeleteObject(hbm);
        }
        result
    }

    fn hbitmap_to_rgba(hbm: *mut c_void) -> Option<(Vec<u8>, u32, u32)> {
        let mut bm = Bitmap {
            bm_type: 0,
            bm_width: 0,
            bm_height: 0,
            bm_width_bytes: 0,
            bm_planes: 0,
            bm_bits_pixel: 0,
            bm_bits: ptr::null_mut(),
        };

        let obj_size = unsafe { GetObjectW(hbm, std::mem::size_of::<Bitmap>() as i32, (&mut bm as *mut Bitmap).cast()) };
        if obj_size == 0 || bm.bm_width <= 0 || bm.bm_height <= 0 {
            return None;
        }

        let w = bm.bm_width as u32;
        let h = bm.bm_height as u32;
        if w > 4096 || h > 4096 {
            return None;
        }

        let mut bmi = BitmapInfo {
            bmi_header: BitmapInfoHeader {
                bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                bi_width: w as i32,
                bi_height: -(h as i32), // top-down DIB
                bi_planes: 1,
                bi_bit_count: 32,
                bi_compression: 0,
                bi_size_image: 0,
                bi_x_pels_per_meter: 0,
                bi_y_pels_per_meter: 0,
                bi_clr_used: 0,
                bi_clr_important: 0,
            },
            bmi_colors: [0],
        };

        let mut pixels = vec![0u8; (w as usize) * (h as usize) * 4];
        let lines = unsafe {
            let hdc = GetDC(ptr::null_mut());
            if hdc.is_null() {
                return None;
            }
            let got = GetDIBits(hdc, hbm, 0, h, pixels.as_mut_ptr().cast(), &mut bmi, DIB_RGB_COLORS);
            ReleaseDC(ptr::null_mut(), hdc);
            got
        };

        if lines == 0 {
            return None;
        }

        // Convert BGRA -> RGBA and fix opaque bitmaps whose alpha channel is all-zero
        let mut any_alpha = false;
        for chunk in pixels.chunks_exact_mut(4) {
            chunk.swap(0, 2);
            if chunk[3] != 0 {
                any_alpha = true;
            }
        }
        if !any_alpha {
            for chunk in pixels.chunks_exact_mut(4) {
                chunk[3] = 255;
            }
        }

        Some((pixels, w, h))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_windows_shell_thumbnail_candidate_extensions() {
        assert!(is_shell_thumbnail_candidate("C:\\Videos\\sample_clip.MOV"));
        assert!(is_shell_thumbnail_candidate("photo.HEIC"));
        assert!(is_shell_thumbnail_candidate("clip.mp4"));
        assert!(!is_shell_thumbnail_candidate("notes.txt"));
    }
}
