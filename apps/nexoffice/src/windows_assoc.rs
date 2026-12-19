//! Đăng ký menu "Mở bằng / Open with" trong Windows File Explorer (phạm vi HKCU —
//! không cần quyền Administrator, không thêm crate mới, gỡ sạch bất cứ lúc nào).

use std::path::Path;

use nexoffice_host::ShellIntegration;

#[cfg(target_os = "windows")]
const EXTENSIONS: &[&str] = &[
    ".docx", ".doc", ".rtf", ".odt", ".md", ".xlsx", ".xlsm", ".xls", ".ods", ".csv", ".pptx",
    ".ppt", ".odp", ".pdf",
];

#[cfg(target_os = "windows")]
const APP_KEY: &str = r"HKCU\Software\Classes\Applications\nexoffice.exe";

pub struct WindowsShellIntegration;

impl ShellIntegration for WindowsShellIntegration {
    fn is_open_with_registered(&self) -> bool {
        #[cfg(target_os = "windows")]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            std::process::Command::new("reg")
                .args(["query", APP_KEY, "/v", "FriendlyAppName"])
                .creation_flags(CREATE_NO_WINDOW)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        }
        #[cfg(not(target_os = "windows"))]
        {
            false
        }
    }

    fn register_open_with(&self) -> Result<String, String> {
        #[cfg(target_os = "windows")]
        {
            let exe = std::env::current_exe()
                .map_err(|e| format!("Không xác định được đường dẫn NexOffice.exe: {e}"))?;
            let exe_str = exe.display().to_string();
            let open_cmd = format!("\"{exe_str}\" \"%1\"");
            let icon_val = format!("\"{exe_str}\",0");

            run_reg(&[
                "add",
                APP_KEY,
                "/v",
                "FriendlyAppName",
                "/t",
                "REG_SZ",
                "/d",
                "NexOffice",
                "/f",
            ])?;
            run_reg(&[
                "add",
                &format!(r"{APP_KEY}\DefaultIcon"),
                "/ve",
                "/t",
                "REG_SZ",
                "/d",
                &icon_val,
                "/f",
            ])?;
            run_reg(&[
                "add",
                &format!(r"{APP_KEY}\shell\open\command"),
                "/ve",
                "/t",
                "REG_SZ",
                "/d",
                &open_cmd,
                "/f",
            ])?;

            for ext in EXTENSIONS {
                run_reg(&[
                    "add",
                    &format!(r"{APP_KEY}\SupportedTypes"),
                    "/v",
                    ext,
                    "/t",
                    "REG_SZ",
                    "/d",
                    "",
                    "/f",
                ])?;
                run_reg(&[
                    "add",
                    &format!(r"HKCU\Software\Classes\{ext}\OpenWithList\nexoffice.exe"),
                    "/f",
                ])?;
            }
            Ok(
                "Đã đăng ký NexOffice vào menu Open with của Windows File Explorer (HKCU)."
                    .to_string(),
            )
        }
        #[cfg(not(target_os = "windows"))]
        {
            Err("Tích hợp Windows Explorer chỉ khả dụng trên Windows.".to_string())
        }
    }

    fn unregister_open_with(&self) -> Result<String, String> {
        #[cfg(target_os = "windows")]
        {
            for ext in EXTENSIONS {
                let _ = run_reg(&[
                    "delete",
                    &format!(r"HKCU\Software\Classes\{ext}\OpenWithList\nexoffice.exe"),
                    "/f",
                ]);
            }
            let _ = run_reg(&["delete", APP_KEY, "/f"]);
            Ok("Đã gỡ NexOffice khỏi menu Open with của Windows File Explorer.".to_string())
        }
        #[cfg(not(target_os = "windows"))]
        {
            Err("Tích hợp Windows Explorer chỉ khả dụng trên Windows.".to_string())
        }
    }

    fn open_data_dir(&self, dir: &Path) -> Result<(), String> {
        let _ = std::fs::create_dir_all(dir);
        #[cfg(target_os = "windows")]
        {
            std::process::Command::new("explorer")
                .arg(dir)
                .spawn()
                .map_err(|e| format!("Không mở được File Explorer: {e}"))?;
            Ok(())
        }
        #[cfg(not(target_os = "windows"))]
        {
            let _ = dir;
            Err("Mở thư mục chỉ hỗ trợ trên Windows.".to_string())
        }
    }
}

#[cfg(target_os = "windows")]
fn run_reg(args: &[&str]) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new("reg")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Không chạy được reg.exe: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("Lệnh reg thất bại: {}", err.trim()));
    }
    Ok(())
}
