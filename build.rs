//! Embeds the application icon and version information into the executable.
//! Uses the Windows SDK resource compiler; if rc.exe is unavailable the app
//! still builds, only without the shell icon.

use std::path::PathBuf;
use std::process::Command;

fn find_rc() -> Option<PathBuf> {
    if let Ok(path) = std::env::var("RC_EXE") {
        let p = PathBuf::from(path);
        if p.is_file() {
            return Some(p);
        }
    }
    let kits = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut best: Option<(Vec<u32>, PathBuf)> = None;
    if let Ok(entries) = std::fs::read_dir(&kits) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let digits: Vec<u32> = name
                .split('.')
                .take_while(|part| part.chars().all(|c| c.is_ascii_digit()))
                .filter_map(|part| part.parse::<u32>().ok())
                .collect();
            if digits.is_empty() {
                continue;
            }
            let files: Vec<&str> = if cfg!(target_arch = "aarch64") {
                vec!["arm64"]
            } else {
                vec!["x64", "x86"]
            };
            for arch in files {
                let candidate = entry.path().join(arch).join("rc.exe");
                if candidate.is_file() {
                    let better = match &best {
                        Some((key, _)) => digits > *key,
                        None => true,
                    };
                    if better {
                        best = Some((digits.clone(), candidate));
                    }
                    break;
                }
            }
        }
    }
    best.map(|(_, path)| path)
}

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=RC_EXE");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env != "msvc" {
        println!("cargo:warning=resource compilation skipped (non-MSVC target)");
        return;
    }
    let rc = match find_rc() {
        Some(path) => path,
        None => {
            println!("cargo:warning=rc.exe not found: executable icon/version resources skipped");
            return;
        }
    };
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let src = manifest.join("assets").join("app.rc");
    let res = out_dir.join("app.res");
    let status = Command::new(&rc)
        .arg("/nologo")
        .arg(format!("/fo{}", res.display()))
        .arg(format!("/I{}", manifest.join("assets").display()))
        .arg(&src)
        .status();
    match status {
        Ok(status) if status.success() && res.is_file() => {
            println!("cargo:rustc-link-arg-bins={}", res.display());
        }
        Ok(status) => println!(
            "cargo:warning=rc.exe failed with {status}: icon and version resources are missing"
        ),
        Err(err) => println!("cargo:warning=rc.exe could not run: {err}"),
    }
}
