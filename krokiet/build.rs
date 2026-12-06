use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn embed_windows_icon_if_gnu() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("gnu")
    {
        return;
    }

    let manifest_dir = match env::var("CARGO_MANIFEST_DIR") {
        Ok(d) => PathBuf::from(d),
        Err(_) => return,
    };
    let icon_path = manifest_dir.join("icons").join("custom_logo.ico");
    println!("cargo:rerun-if-changed={}", icon_path.display());
    if !icon_path.is_file() {
        return;
    }

    let out_dir = match env::var("OUT_DIR") {
        Ok(d) => PathBuf::from(d),
        Err(_) => return,
    };
    let rc_path = out_dir.join("krokiet_icon.rc");
    let obj_path = out_dir.join("krokiet_icon.o");
    let escaped_icon = icon_path.to_string_lossy().replace('\\', "/");
    let rc_content = format!("1 ICON \"{escaped_icon}\"\n");
    if fs::write(&rc_path, rc_content).is_err() {
        return;
    }

    let windres_candidates = ["windres", "x86_64-w64-mingw32-windres"];
    for tool in windres_candidates {
        if let Ok(status) = Command::new(tool)
            .args([
                "-O",
                "coff",
                "-i",
                &rc_path.to_string_lossy(),
                "-o",
                &obj_path.to_string_lossy(),
            ])
            .status()
        {
            if status.success() && obj_path.is_file() {
                println!("cargo:rustc-link-arg-bin=krokiet={}", obj_path.display());
                return;
            }
        }
    }
}

fn main() {
    embed_windows_icon_if_gnu();

    if env::var("SLINT_STYLE").is_err() || env::var("SLINT_STYLE") == Ok(String::new()) {
        slint_build::compile_with_config(
            "ui/main_window.slint",
            slint_build::CompilerConfiguration::new().with_style("fluent-dark".into()),
        )
        .expect("Unable to compile slint file");
    } else {
        slint_build::compile("ui/main_window.slint").expect("Unable to compile slint file");
    }
}
