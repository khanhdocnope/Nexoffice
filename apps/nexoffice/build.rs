//! Nhúng `assets/app-icon/nexoffice.ico` trực tiếp vào tài nguyên PE của `nexoffice.exe` trên Windows MSVC
//! bằng `rc.exe` sẵn có của Windows SDK (không cần thêm crate phụ thuộc mới).

fn main() {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_os != "windows" || target_env != "msvc" {
        return;
    }

    let manifest_dir = match std::env::var_os("CARGO_MANIFEST_DIR") {
        Some(v) => std::path::PathBuf::from(v),
        None => return,
    };
    let ico_path = manifest_dir
        .join("..")
        .join("..")
        .join("assets")
        .join("app-icon")
        .join("nexoffice.ico");
    println!("cargo:rerun-if-changed={}", ico_path.display());
    if !ico_path.is_file() {
        println!(
            "cargo:warning=Không tìm thấy icon {}, bỏ qua nhúng icon vào exe",
            ico_path.display()
        );
        return;
    }

    let Some(rc_exe) = find_rc_exe() else {
        println!("cargo:warning=Không tìm thấy rc.exe (Windows SDK), bỏ qua nhúng icon vào exe");
        return;
    };

    let out_dir = match std::env::var_os("OUT_DIR") {
        Some(v) => std::path::PathBuf::from(v),
        None => return,
    };
    let rc_file = out_dir.join("nexoffice.rc");
    let res_file = out_dir.join("nexoffice.res");

    // Dùng forward slash trong file .rc để tránh phải escape backslash.
    let ico_escaped = ico_path.to_string_lossy().replace('\\', "/");
    let rc_content = format!("1 ICON \"{ico_escaped}\"\n");
    if let Err(err) = std::fs::write(&rc_file, rc_content) {
        println!("cargo:warning=Không ghi được nexoffice.rc: {err}");
        return;
    }

    let status = std::process::Command::new(&rc_exe)
        .args(["/nologo", "/fo"])
        .arg(&res_file)
        .arg(&rc_file)
        .status();
    match status {
        Ok(s) if s.success() => {
            println!("cargo:rustc-link-arg-bins={}", res_file.display());
        }
        Ok(s) => {
            println!("cargo:warning=rc.exe thất bại (exit {s}), bỏ qua nhúng icon vào exe");
        }
        Err(err) => {
            println!("cargo:warning=Không chạy được rc.exe: {err}");
        }
    }
}

fn find_rc_exe() -> Option<std::path::PathBuf> {
    if std::process::Command::new("rc.exe")
        .arg("/?")
        .output()
        .is_ok()
    {
        return Some(std::path::PathBuf::from("rc.exe"));
    }

    let pf86 = std::env::var_os("ProgramFiles(x86)")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(r"C:\Program Files (x86)"));
    let bin_root = pf86.join("Windows Kits").join("10").join("bin");
    let mut versions: Vec<std::path::PathBuf> = std::fs::read_dir(bin_root)
        .ok()?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    versions.sort();
    for ver in versions.into_iter().rev() {
        for arch in ["x64", "x86", "arm64"] {
            let candidate = ver.join(arch).join("rc.exe");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}
