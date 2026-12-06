// Remove console window in Windows OS
#![windows_subsystem = "windows"]
#![allow(clippy::allow_attributes)]
#![allow(clippy::indexing_slicing)]

use std::process;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, unbounded};
use czkawka_core::common::basic_gui_cli::process_cli_args;
use czkawka_core::common::config_cache_path::{print_infos_and_warnings, set_config_cache_path};
use czkawka_core::common::ffmpeg_utils::{check_if_ffprobe_ffmpeg_exists, get_working_hardware_encoders};
use czkawka_core::common::image::register_image_decoding_hooks;
use czkawka_core::common::logger::{filtering_messages, print_version_mode, setup_logger};
use czkawka_core::common::progress_data::ProgressData;
use czkawka_core::tools::video_optimizer::HardwareEncoder;
use file_actions::connect_clean_exif::connect_clean;
use file_actions::connect_delete::{connect_delete_button, connect_trash_button};
use file_actions::connect_hardlink::connect_hardlink;
use file_actions::connect_move::connect_move;
use file_actions::connect_optimize_video::connect_optimize_video;
use file_actions::connect_rename::connect_rename;
use file_actions::connect_symlink::connect_symlink;
use log::{error, info};
use slint::{Timer, TimerMode, VecModel};

use crate::clear_outdated_video_thumbnails::clear_outdated_video_thumbnails;
use crate::common::{check_if_all_included_dirs_are_referenced, check_if_there_are_any_included_folders};
use crate::connect_build_info::{apply_build_info, connect_build_info, start_build_info_background_probes};
use crate::connect_clean_cache::connect_clean_cache;
use crate::connect_compare::connect_compare;
use crate::connect_directories_changes::connect_add_remove_directories;
use crate::connect_open::connect_open_items;
use crate::connect_progress_receiver::connect_progress_gathering;
use crate::connect_row_selection::connect_row_selections;
use crate::connect_save::connect_save;
use crate::connect_scan::connect_scan_button;
use crate::connect_select::connect_select;
use crate::connect_show_confirmation::connect_show_confirmation;
use crate::connect_show_preview::connect_show_preview;
use crate::connect_sort::{connect_sort, connect_sort_column};
use crate::connect_stop::connect_stop_button;
use crate::connect_tab_changed::connect_tab_changed;
use crate::connect_translation::connect_translations;
use crate::create_calculate_task_size::create_calculate_task_size;
use crate::set_initial_gui_info::set_initial_gui_infos;
use crate::set_initial_scroll_list_data_indexes::set_initial_scroll_list_data_indexes;
// TODO - at start this should be used, to be sure that rust models are in sync with slint models
// currently I need to do this manually - https://github.com/slint-ui/slint/issues/7632
// use crate::set_initial_gui_info::set_initial_gui_infos;
use crate::settings::{connect_changing_settings_preset, create_default_settings_files, load_initial_settings_from_file, save_all_settings_to_file, set_initial_settings_to_gui};
use crate::shared_models::SharedModels;

mod audio_player;
mod clear_outdated_video_thumbnails;
mod common;
mod connect_build_info;
mod connect_clean_cache;
mod connect_compare;
mod connect_directories_changes;
mod connect_open;
mod connect_progress_receiver;
mod connect_rfd;
mod connect_row_selection;
mod connect_save;
mod connect_scan;
mod connect_select;
mod connect_show_confirmation;
mod connect_show_preview;
mod connect_sort;
mod connect_stop;
mod connect_tab_changed;
mod connect_translation;
mod create_calculate_task_size;
mod file_actions;
mod localizer_krokiet;
mod model_operations;
mod notification_manager;
mod set_initial_gui_info;
mod set_initial_scroll_list_data_indexes;
mod settings;
mod shared_models;
mod simpler_model;
#[cfg(test)]
mod test_common;
mod thumbnail_loader;

// Slint's generated code triggers many clippy lints (unwrap_used, indexing_slicing, ...)
// that we enforce ourselves but cannot influence in third-party generated code.
#[allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction, clippy::cargo, unused_qualifications)]
mod ui {
    slint::include_modules!();
}
pub use ui::*;

fn main() {
    ensure_ffmpeg_in_path();
    register_image_decoding_hooks();
    let config_cache_path_set_result = set_config_cache_path("Czkawka", "Krokiet");
    let cli_args = process_cli_args("Krokiet", "krokiet_gui", std::env::args().skip(1).collect());

    let (base_settings, custom_settings, preset_to_load) = load_initial_settings_from_file(cli_args.as_ref());
    if base_settings.use_manual_application_scale {
        // SAFETY:
        // set_var is safe when using on single threaded context
        unsafe {
            std::env::set_var("SLINT_SCALE_FACTOR", format!("{:.2}", base_settings.manual_application_scale));
        }
    }

    setup_logger(false, "krokiet", filtering_messages);
    print_version_mode("Krokiet");
    print_infos_and_warnings(config_cache_path_set_result.infos, config_cache_path_set_result.warnings);
    print_krokiet_features();

    create_default_settings_files();

    let app = match MainWindow::new() {
        Ok(app) => app,
        Err(e) => {
            error!("Error during creating main window: {e}");
            show_critical_error(e.to_string());
            return;
        }
    };

    #[cfg(feature = "audio")]
    app.global::<GuiState>().set_audio_feature_enabled(true);

    app.global::<GuiState>().set_notifications_feature_enabled(true);

    let (progress_sender, progress_receiver): (Sender<ProgressData>, Receiver<ProgressData>) = unbounded();
    let stop_flag: Arc<AtomicBool> = Arc::default();

    zeroing_all_models(&app);

    let shared_models = SharedModels::new_shared();

    // Create audio player for scan completion notifications
    let audio_player = Arc::new(crate::audio_player::AudioPlayer::new());

    set_initial_gui_infos(&app);

    set_initial_scroll_list_data_indexes(&app);

    let original_preset_idx = base_settings.default_preset;
    let cli_tool = cli_args.as_ref().and_then(|c| c.tool);
    let cli_start_scan = cli_args.as_ref().is_some_and(|c| c.start_scan);
    let cli_exit_after_scan = cli_args.as_ref().is_some_and(|c| c.exit_after_scan);
    let explicit_cli_preset_used = cli_args.as_ref().is_some_and(|c| c.preset.is_some());
    set_initial_settings_to_gui(&app, &base_settings, &custom_settings, cli_args, preset_to_load);

    if let Some(tool) = cli_tool {
        app.global::<GuiState>().set_active_tab(ActiveTab::from_tool_type(tool));
        app.global::<Callabler>().invoke_tab_changed();
    }

    if cli_start_scan && (!check_if_there_are_any_included_folders(&app) || check_if_all_included_dirs_are_referenced(&app)) {
        error!("Cannot start the requested scan: no included folders are configured, or all included folders are marked as referenced.");
        process::exit(1);
    }

    update_available_hardware_encoders(&app);
    apply_build_info(&app);
    connect_build_info(&app);
    start_build_info_background_probes(&app);

    connect_delete_button(&app, progress_sender.clone(), stop_flag.clone());
    connect_trash_button(&app, progress_sender.clone(), stop_flag.clone());
    connect_scan_button(&app, progress_sender.clone(), stop_flag.clone(), Arc::clone(&shared_models), Arc::clone(&audio_player));
    connect_stop_button(&app, stop_flag.clone());
    connect_open_items(&app);
    connect_progress_gathering(&app, progress_receiver);
    connect_add_remove_directories(&app);
    connect_show_preview(&app, Arc::clone(&shared_models));
    thumbnail_loader::connect_thumbnail_requests(&app);
    connect_compare(&app, Arc::clone(&shared_models));
    connect_translations(&app);
    connect_changing_settings_preset(&app);
    connect_select(&app, &shared_models);
    connect_move(&app, progress_sender.clone(), stop_flag.clone());
    connect_rename(&app, progress_sender.clone(), stop_flag.clone());
    connect_optimize_video(&app, progress_sender.clone(), stop_flag.clone());
    connect_clean(&app, progress_sender.clone(), stop_flag.clone());
    connect_hardlink(&app, progress_sender.clone(), stop_flag.clone());
    connect_symlink(&app, progress_sender, stop_flag);
    connect_save(&app, Arc::clone(&shared_models));
    connect_row_selections(&app);
    connect_sort(&app);
    connect_sort_column(&app);
    let (task_sender, task_receiver) = std::sync::mpsc::channel();
    connect_tab_changed(&app, task_sender.clone());
    create_calculate_task_size(task_receiver);
    connect_clean_cache(&app, task_sender);
    connect_show_confirmation(&app, Arc::clone(&shared_models));

    clear_outdated_video_thumbnails(&app);

    // Sync native Windows 11 DWM titlebar with VaultPass dark/light theme
    app.global::<Callabler>().on_native_theme_sync(apply_native_titlebar_theme);
    let _titlebar_sync_timer = {
        let weak = app.as_weak();
        let timer = Timer::default();
        timer.start(TimerMode::SingleShot, Duration::from_millis(120), move || {
            if let Some(app) = weak.upgrade() {
                apply_native_titlebar_theme(app.global::<Settings>().get_dark_theme());
            }
        });
        timer
    };

    // Popups gather their size, after starting/closing popup at least once
    // This is simpler solution, than setting sizes of popups manually for each language
    app.invoke_initialize_popup_sizes();

    let _exit_after_scan_timer = cli_exit_after_scan.then(|| {
        let weak = app.as_weak();
        let timer = Timer::default();
        timer.start(TimerMode::Repeated, Duration::from_millis(200), move || {
            let Some(app) = weak.upgrade() else { return };
            if !app.get_scanning() {
                slint::quit_event_loop().expect("event loop must be running while this timer fires");
            }
        });
        timer
    });

    if cli_start_scan {
        app.set_scanning(true);
        app.set_text_summary_text(app.global::<Translations>().get_searching_text());
        let active_tab = app.global::<GuiState>().get_active_tab();
        app.invoke_scan_starting(active_tab);
    }

    match app.run() {
        Ok(()) => {
            save_all_settings_to_file(&app, original_preset_idx, explicit_cli_preset_used);
        }
        Err(e) => {
            error!("Error during running the application: {e}");
            show_critical_error(e.to_string());
        }
    }
}

pub fn show_critical_error(error: String) {
    rfd::MessageDialog::new()
        .set_title(flk!("rust_init_error_title"))
        .set_description(&flk!("rust_init_error_message", error_message = error))
        .show();
}

#[cfg(windows)]
fn has_both_ffmpeg_binaries(dir: &std::path::Path) -> bool {
    dir.join("ffmpeg.exe").is_file() && dir.join("ffprobe.exe").is_file()
}

#[cfg(windows)]
fn discover_ffmpeg_dir() -> Option<std::path::PathBuf> {
    let mut candidates: Vec<std::path::PathBuf> = Vec::new();

    if let Ok(exe_path) = std::env::current_exe()
        && let Some(exe_dir) = exe_path.parent()
    {
        candidates.push(exe_dir.to_path_buf());
        candidates.push(exe_dir.join("ffmpeg"));
        candidates.push(exe_dir.join("ffmpeg").join("bin"));
        candidates.push(exe_dir.join("bin"));
    }

    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let local = std::path::PathBuf::from(local_app_data);
        candidates.push(local.join("Microsoft").join("WinGet").join("Links"));

        let packages_dir = local.join("Microsoft").join("WinGet").join("Packages");
        if let Ok(entries) = std::fs::read_dir(&packages_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if !name.contains("ffmpeg") {
                    continue;
                }
                let pkg_path = entry.path();
                candidates.push(pkg_path.clone());
                candidates.push(pkg_path.join("bin"));
                if let Ok(sub_entries) = std::fs::read_dir(&pkg_path) {
                    for sub in sub_entries.flatten() {
                        let sub_path = sub.path();
                        if sub_path.is_dir() {
                            candidates.push(sub_path.clone());
                            candidates.push(sub_path.join("bin"));
                        }
                    }
                }
            }
        }
    }

    if let Ok(user_profile) = std::env::var("USERPROFILE") {
        let home = std::path::PathBuf::from(user_profile);
        candidates.push(home.join("scoop").join("shims"));
        candidates.push(home.join("scoop").join("apps").join("ffmpeg").join("current").join("bin"));
    }

    candidates.push(std::path::PathBuf::from(r"C:\ffmpeg\bin"));
    candidates.push(std::path::PathBuf::from(r"C:\ffmpeg"));
    candidates.push(std::path::PathBuf::from(r"C:\Program Files\ffmpeg\bin"));

    candidates.into_iter().find(|dir| has_both_ffmpeg_binaries(dir))
}

fn ensure_ffmpeg_in_path() {
    #[cfg(windows)]
    {
        if check_if_ffprobe_ffmpeg_exists() {
            return;
        }
        if let Some(ffmpeg_dir) = discover_ffmpeg_dir() {
            let mut paths: Vec<std::path::PathBuf> = vec![ffmpeg_dir];
            if let Some(existing) = std::env::var_os("PATH") {
                paths.extend(std::env::split_paths(&existing));
            }
            if let Ok(joined) = std::env::join_paths(paths) {
                // SAFETY: called at the very start of main() before spawning any threads.
                unsafe {
                    std::env::set_var("PATH", joined);
                }
            }
        }
    }
}

pub(crate) fn zeroing_all_models(app: &MainWindow) {
    app.set_empty_folder_model(Rc::new(VecModel::default()).into());
    app.set_empty_files_model(Rc::new(VecModel::default()).into());
    app.set_similar_images_model(Rc::new(VecModel::default()).into());
    app.set_duplicate_files_model(Rc::new(VecModel::default()).into());
    app.set_similar_music_model(Rc::new(VecModel::default()).into());
    app.set_big_files_model(Rc::new(VecModel::default()).into());
    app.set_bad_extensions_model(Rc::new(VecModel::default()).into());
    app.set_bad_names_model(Rc::new(VecModel::default()).into());
    app.set_broken_files_model(Rc::new(VecModel::default()).into());
    app.set_similar_videos_model(Rc::new(VecModel::default()).into());
    app.set_invalid_symlinks_model(Rc::new(VecModel::default()).into());
    app.set_temporary_files_model(Rc::new(VecModel::default()).into());
    app.set_video_optimizer_model(Rc::new(VecModel::default()).into());
}

#[allow(clippy::allow_attributes)]
#[allow(unfulfilled_lint_expectations)] // Happens only on release build
#[expect(clippy::vec_init_then_push)]
#[expect(unused_mut)]
pub(crate) fn print_available_hw_accelerations() {
    let hw_accels = czkawka_core::common::ffmpeg_utils::get_available_hw_accelerations();
    info!("Available HW accelerations({}): [{}]", hw_accels.len(), hw_accels.join(", "));
}

/// Probe which hardware encoders actually work on this machine and restrict the combo-box
/// model to those. Runs in a background thread with per-encoder timeouts so driver issues
/// or device initialization problems cannot stall the event loop. If ffmpeg is absent the
/// default hardcoded list is kept.
fn update_available_hardware_encoders(app: &MainWindow) {
    let settings = app.global::<Settings>();
    let current_value = settings.get_video_optimizer_sub_hardware_encoder_value().to_string();

    let app_weak = app.as_weak();
    std::thread::spawn(move || {
        print_available_hw_accelerations();
        if !check_if_ffprobe_ffmpeg_exists() {
            return;
        }
        let working = get_working_hardware_encoders();
        info!(
            "Working HW encoders({}): [{}]",
            working.len(),
            working.iter().map(|e| e.as_display_name()).collect::<Vec<_>>().join(", ")
        );

        let _ = slint::invoke_from_event_loop(move || {
            let Some(app) = app_weak.upgrade() else { return };
            let settings = app.global::<Settings>();
            let current_encoder = current_value.to_lowercase().parse::<HardwareEncoder>().unwrap_or_default();

            let all_encoders: Vec<HardwareEncoder> = std::iter::once(HardwareEncoder::None).chain(working).collect();
            let new_index = all_encoders.iter().position(|&e| e == current_encoder).unwrap_or(0) as i32;
            let config: Vec<slint::SharedString> = all_encoders.iter().map(|e| slint::SharedString::from(e.as_display_name())).collect();

            settings.set_video_optimizer_sub_hardware_encoder_config(Rc::new(VecModel::from(config)).into());
            settings.set_video_optimizer_sub_hardware_encoder_index(new_index);
        });
    });
}

#[allow(clippy::allow_attributes)]
#[allow(clippy::vec_init_then_push)]
pub(crate) fn print_krokiet_features() {
    let mut features: Vec<&str> = Vec::new();

    #[cfg(feature = "audio")]
    features.push("audio");
    #[cfg(feature = "skia_opengl")]
    features.push("skia_opengl");
    #[cfg(feature = "skia_vulkan")]
    features.push("skia_vulkan");
    #[cfg(feature = "software")]
    features.push("software");
    #[cfg(feature = "femtovg")]
    features.push("femtovg");
    #[cfg(feature = "winit_femtovg")]
    features.push("winit_femtovg");
    #[cfg(feature = "winit_skia_opengl")]
    features.push("winit_skia_opengl");
    #[cfg(feature = "winit_skia_vulkan")]
    features.push("winit_skia_vulkan");
    #[cfg(feature = "winit_software")]
    features.push("winit_software");
    #[cfg(feature = "femtovg_wgpu")]
    features.push("femtovg_wgpu");

    info!("Krokiet features({}): [{}]", features.len(), features.join(", "));
}

#[cfg(windows)]
fn apply_native_titlebar_theme(dark: bool) {
    use std::ffi::{CStr, c_void};

    type Hwnd = *mut c_void;
    type Hmodule = *mut c_void;
    type EnumWindowsProc = unsafe extern "system" fn(Hwnd, isize) -> i32;
    type DwmSetWindowAttributeFn = unsafe extern "system" fn(Hwnd, u32, *const c_void, u32) -> i32;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn EnumWindows(lp_enum_func: EnumWindowsProc, l_param: isize) -> i32;
        fn GetWindowThreadProcessId(h_wnd: Hwnd, lpdw_process_id: *mut u32) -> u32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcessId() -> u32;
        fn LoadLibraryA(lp_lib_file_name: *const i8) -> Hmodule;
        fn GetProcAddress(h_module: Hmodule, lp_proc_name: *const i8) -> *const c_void;
    }

    struct EnumState {
        pid: u32,
        dark: bool,
        dwm_set: DwmSetWindowAttributeFn,
    }

    unsafe extern "system" fn enum_cb(hwnd: Hwnd, l_param: isize) -> i32 {
        let state = unsafe { &*(l_param as *const EnumState) };
        let mut wpid: u32 = 0;
        unsafe { GetWindowThreadProcessId(hwnd, &raw mut wpid) };
        if wpid == state.pid {
            const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
            const DWMWA_USE_IMMERSIVE_DARK_MODE_PRE20H1: u32 = 19;
            const DWMWA_CAPTION_COLOR: u32 = 35;
            const DWMWA_TEXT_COLOR: u32 = 36;

            let use_dark: i32 = i32::from(state.dark);
            let caption_bgr: u32 = if state.dark { 0x0016_0D09 } else { 0x00F9_F5F1 };
            let text_bgr: u32 = if state.dark { 0x00FB_F4EE } else { 0x002A_170F };

            unsafe {
                let hr = (state.dwm_set)(
                    hwnd,
                    DWMWA_USE_IMMERSIVE_DARK_MODE,
                    (&raw const use_dark).cast(),
                    std::mem::size_of::<i32>() as u32,
                );
                if hr != 0 {
                    let _ = (state.dwm_set)(
                        hwnd,
                        DWMWA_USE_IMMERSIVE_DARK_MODE_PRE20H1,
                        (&raw const use_dark).cast(),
                        std::mem::size_of::<i32>() as u32,
                    );
                }
                let _ = (state.dwm_set)(
                    hwnd,
                    DWMWA_CAPTION_COLOR,
                    (&raw const caption_bgr).cast(),
                    std::mem::size_of::<u32>() as u32,
                );
                let _ = (state.dwm_set)(
                    hwnd,
                    DWMWA_TEXT_COLOR,
                    (&raw const text_bgr).cast(),
                    std::mem::size_of::<u32>() as u32,
                );
            }
        }
        1
    }

    let dwmapi_name = c"dwmapi.dll";
    let proc_name = CStr::from_bytes_with_nul(b"DwmSetWindowAttribute\0").expect("valid CStr");
    unsafe {
        let module = LoadLibraryA(dwmapi_name.as_ptr());
        if module.is_null() {
            return;
        }
        let proc_ptr = GetProcAddress(module, proc_name.as_ptr());
        if proc_ptr.is_null() {
            return;
        }
        let dwm_set: DwmSetWindowAttributeFn = std::mem::transmute(proc_ptr);
        let state = EnumState {
            pid: GetCurrentProcessId(),
            dark,
            dwm_set,
        };
        let _ = EnumWindows(enum_cb, (&raw const state) as isize);
    }
}

#[cfg(not(windows))]
fn apply_native_titlebar_theme(_dark: bool) {}
