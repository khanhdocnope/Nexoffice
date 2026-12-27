//! Kênh IPC cục bộ (Windows Named Pipe, 0 kết nối mạng) giữa `nexoffice-cli` và tiến trình `NexOffice.exe`.
//! Sử dụng cùng giao thức `OPEN\t<đường dẫn>...` -> `ok\n` với `apps/nexoffice/src/single_instance.rs`.

use std::io::{BufRead as _, BufReader, Write as _};
use std::path::PathBuf;

/// Mã hóa danh sách đường dẫn theo định dạng một dòng của `single_instance`.
pub fn encode_open_message(paths: &[PathBuf]) -> String {
    let mut out = String::from("OPEN");
    for path in paths {
        out.push('\t');
        for ch in path.to_string_lossy().chars() {
            match ch {
                '\\' => out.push_str("\\\\"),
                '\t' => out.push_str("\\t"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                c => out.push(c),
            }
        }
    }
    out.push('\n');
    out
}

/// Tên Named Pipe mặc định cho phiên đăng nhập Windows hiện tại (khớp `NexOffice.exe`).
#[cfg(windows)]
pub fn default_pipe_name() -> String {
    #[link(name = "kernel32")]
    #[allow(unsafe_code)] // FFI kernel32 có chủ đích, như điểm gọi ở dưới.
    unsafe extern "system" {
        fn GetCurrentProcessId() -> u32;
        fn ProcessIdToSessionId(dwProcessId: u32, pSessionId: *mut u32) -> i32;
    }

    let user: String = std::env::var("USERNAME")
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .take(24)
        .collect();
    let mut sid = 0u32;
    // SAFETY: Truyền con trỏ stack hợp lệ tới biến `sid`.
    #[allow(unsafe_code)]
    let ok = unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut sid) };
    let session = if ok != 0 {
        format!("s{sid}")
    } else {
        "default".to_string()
    };
    if user.is_empty() {
        format!(r"\\.\pipe\nexoffice-single-instance-{session}")
    } else {
        format!(r"\\.\pipe\nexoffice-single-instance-{user}-{session}")
    }
}

#[cfg(not(windows))]
pub fn default_pipe_name() -> String {
    String::new()
}

/// Gửi yêu cầu mở tệp sang phiên bản `NexOffice.exe` đang chạy qua pipe cục bộ.
pub fn send_open_to_pipe(pipe_name: &str, files: &[PathBuf]) -> Result<(), String> {
    if pipe_name.is_empty() {
        return Err("Kênh pipe cục bộ chỉ hỗ trợ trên Windows.".to_string());
    }
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(pipe_name)
        .map_err(|e| format!("Không kết nối được pipe cục bộ `{pipe_name}` (NexOffice.exe có đang chạy không?): {e}"))?;
    let payload = encode_open_message(files);
    file.write_all(payload.as_bytes())
        .map_err(|e| format!("Lỗi ghi pipe cục bộ: {e}"))?;
    file.flush()
        .map_err(|e| format!("Lỗi flush pipe cục bộ: {e}"))?;
    let mut ack = String::new();
    BufReader::new(file)
        .read_line(&mut ack)
        .map_err(|e| format!("Lỗi đọc phản hồi từ NexOffice.exe: {e}"))?;
    if ack.trim() == "ok" {
        Ok(())
    } else {
        Err(format!(
            "Phiên bản NexOffice.exe trả về phản hồi không hợp lệ: {:?}",
            ack.trim()
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_open_message_escapes_tabs_and_backslashes() {
        let msg = encode_open_message(&[PathBuf::from(r"C:\work\a\tb.docx")]);
        assert_eq!(msg, "OPEN\tC:\\\\work\\\\a\\\\tb.docx\n");
    }

    #[test]
    fn default_pipe_name_uses_local_windows_pipe_prefix_when_applicable() {
        let name = default_pipe_name();
        if cfg!(windows) {
            assert!(name.starts_with(r"\\.\pipe\nexoffice-single-instance-"));
        } else {
            assert!(name.is_empty());
        }
    }
}
