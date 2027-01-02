//! Đảm bảo chỉ có một cửa sổ NexOffice cho mỗi phiên đăng nhập Windows bằng Named Pipe.
//! Phiên bản thứ hai gửi danh sách tệp (đường dẫn tuyệt đối) qua `\\.\pipe\nexoffice-single-instance-...`
//! cho phiên bản đang chạy rồi thoát. Dùng thuần `std` + Win32 FFI (`kernel32`) để không thêm crate mới.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock, mpsc};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IncomingOpen {
    pub files: Vec<PathBuf>,
    pub focus: bool,
}

pub enum Claim {
    /// Đã chuyển giao đối số cho phiên bản đang chạy; tiến trình mới có thể thoát.
    HandedOff,
    /// Tiến trình hiện tại là bản chính: giữ đầu nhận kênh IPC.
    Primary(Server),
    /// Không bật được single-instance (hoặc hệ điều hành khác): chạy độc lập bình thường.
    Alone,
}

/// Một lệnh từ tiến trình thứ hai/CLI: mở tệp (một chiều) hoặc lệnh hai chiều cần GUI trả lời.
#[derive(Debug)]
pub enum Incoming {
    Open(IncomingOpen),
    Command(CommandRequest),
}

impl PartialEq for Incoming {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Incoming::Open(a), Incoming::Open(b)) => a == b,
            _ => false,
        }
    }
}

/// Lệnh hai chiều: GUI gửi dòng phản hồi đã mã hoá qua kênh trả lời.
#[derive(Debug)]
pub struct CommandRequest {
    pub method: String,
    pub param: Option<String>,
    pub reply: mpsc::Sender<String>,
}

pub struct Server {
    rx: mpsc::Receiver<Incoming>,
    ctx: Arc<OnceLock<egui::Context>>,
}

impl Server {
    pub fn bind_context(&self, ctx: &egui::Context) {
        let _ = self.ctx.set(ctx.clone());
    }

    pub fn drain(&self) -> Vec<Incoming> {
        let mut out = Vec::new();
        while let Ok(msg) = self.rx.try_recv() {
            out.push(msg);
        }
        out
    }
}

/// Chuyển các đường dẫn dòng lệnh thành đường dẫn tuyệt đối theo thư mục làm việc của tiến trình gọi.
pub fn absolutize(paths: &[PathBuf]) -> Vec<PathBuf> {
    paths
        .iter()
        .map(|p| std::path::absolute(p).unwrap_or_else(|_| p.clone()))
        .collect()
}

/// Escape một trường cho giao thức dòng tab (dùng chung cho đường dẫn và văn bản tài liệu).
fn escape_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    out
}

/// Mã hóa danh sách đường dẫn thành thông điệp một dòng (escape `\\` và `\n`/`\r`).
fn encode_message(paths: &[PathBuf]) -> String {
    let mut out = String::from("OPEN");
    for path in paths {
        out.push('\t');
        out.push_str(&escape_field(&path.to_string_lossy()));
    }
    out.push('\n');
    out
}

fn decode_message(line: &str) -> Option<IncomingOpen> {
    let trimmed = line.trim_end_matches(['\r', '\n']);
    let rest = trimmed.strip_prefix("OPEN")?;
    if rest.is_empty() {
        return Some(IncomingOpen {
            files: Vec::new(),
            focus: true,
        });
    }
    let rest = rest.strip_prefix('\t')?;
    let mut files = Vec::new();
    for part in rest.split('\t') {
        let mut path = String::with_capacity(part.len());
        let mut chars = part.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                match chars.next()? {
                    '\\' => path.push('\\'),
                    't' => path.push('\t'),
                    'n' => path.push('\n'),
                    'r' => path.push('\r'),
                    _ => return None,
                }
            } else {
                path.push(ch);
            }
        }
        if !path.is_empty() {
            files.push(PathBuf::from(path));
        }
    }
    Some(IncomingOpen { files, focus: true })
}

/// Giải mã dòng lệnh hai chiều `CMD\t<method>[\t<param đã escape>]`.
fn decode_command(line: &str) -> Option<(String, Option<String>)> {
    let trimmed = line.trim_end_matches(['\r', '\n']);
    let rest = trimmed.strip_prefix("CMD\t")?;
    let (method, param) = match rest.split_once('\t') {
        Some((m, p)) => (m.trim(), Some(decode_field_text(p))),
        None => (rest.trim(), None),
    };
    (!method.is_empty()).then(|| (method.to_string(), param))
}

/// Giải mã một trường đã escape theo giao thức dòng tab (mirror của `escape_field`).
fn decode_field_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some(other) => out.push(other),
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Dòng phản hồi thành công cho lệnh `active_document`.
pub fn encode_active_response(
    kind: &str,
    title: &str,
    path: Option<&std::path::Path>,
    dirty: bool,
) -> String {
    format!(
        "OK\tactive\t{}\t{}\t{}\t{}\n",
        kind,
        escape_field(title),
        path.map(|p| escape_field(&p.to_string_lossy()))
            .unwrap_or_default(),
        if dirty { 1 } else { 0 }
    )
}

/// Dòng phản hồi thành công cho lệnh đọc văn bản (`read_active`).
pub fn encode_text_response(text: &str) -> String {
    format!("OK\ttext\t{}\n", escape_field(text))
}

/// Dòng phản hồi lỗi chung cho lệnh hai chiều.
pub fn encode_error_response(msg: &str) -> String {
    format!("ERR\t{}\n", escape_field(msg))
}

#[cfg(target_os = "windows")]
mod win_pipe {
    use super::*;
    use std::ffi::c_void;
    use std::io::{BufRead as _, Write as _};
    use std::os::windows::ffi::OsStrExt as _;
    use std::time::{Duration, Instant};

    type Handle = *mut c_void;
    const INVALID_HANDLE_VALUE: Handle = (-1isize) as Handle;
    const PIPE_ACCESS_DUPLEX: u32 = 0x0000_0003;
    const FILE_FLAG_FIRST_PIPE_INSTANCE: u32 = 0x0008_0000;
    const PIPE_TYPE_BYTE: u32 = 0x0000_0000;
    const PIPE_READMODE_BYTE: u32 = 0x0000_0000;
    const PIPE_WAIT: u32 = 0x0000_0000;
    const PIPE_REJECT_REMOTE_CLIENTS: u32 = 0x0000_0008;
    const PIPE_UNLIMITED_INSTANCES: u32 = 255;
    const TOKEN_QUERY: u32 = 0x0008;
    const TOKEN_USER_CLASS: u32 = 1;
    const SDDL_REVISION_1: u32 = 1;
    const ERROR_ACCESS_DENIED: u32 = 5;
    const ERROR_PIPE_BUSY: u32 = 231;
    const ERROR_PIPE_CONNECTED: u32 = 535;
    const MAX_MESSAGE_BYTES: usize = 1 << 20;

    #[allow(unsafe_code)]
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> Handle;
        fn GetCurrentProcessId() -> u32;
        fn ProcessIdToSessionId(dwProcessId: u32, pSessionId: *mut u32) -> i32;
        fn GetLastError() -> u32;
        fn LocalFree(hMem: Handle) -> Handle;
        fn CreateNamedPipeW(
            lpName: *const u16,
            dwOpenMode: u32,
            dwPipeMode: u32,
            nMaxInstances: u32,
            nOutBufferSize: u32,
            nInBufferSize: u32,
            nDefaultTimeOut: u32,
            lpSecurityAttributes: *mut c_void,
        ) -> Handle;
        fn ConnectNamedPipe(hNamedPipe: Handle, lpOverlapped: *mut c_void) -> i32;
        fn DisconnectNamedPipe(hNamedPipe: Handle) -> i32;
        fn WaitNamedPipeW(lpNamedPipeName: *const u16, nTimeOut: u32) -> i32;
        fn ReadFile(
            hFile: Handle,
            lpBuffer: *mut u8,
            nNumberOfBytesToRead: u32,
            lpNumberOfBytesRead: *mut u32,
            lpOverlapped: *mut c_void,
        ) -> i32;
        fn WriteFile(
            hFile: Handle,
            lpBuffer: *const u8,
            nNumberOfBytesToWrite: u32,
            lpNumberOfBytesWritten: *mut u32,
            lpOverlapped: *mut c_void,
        ) -> i32;
        fn FlushFileBuffers(hFile: Handle) -> i32;
        fn CloseHandle(hObject: Handle) -> i32;
    }

    #[allow(unsafe_code)]
    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn OpenProcessToken(
            ProcessHandle: Handle,
            DesiredAccess: u32,
            TokenHandle: *mut Handle,
        ) -> i32;
        fn GetTokenInformation(
            TokenHandle: Handle,
            TokenInformationClass: u32,
            TokenInformation: *mut c_void,
            TokenInformationLength: u32,
            ReturnLength: *mut u32,
        ) -> i32;
        fn ConvertSidToStringSidW(Sid: *mut c_void, StringSid: *mut *mut u16) -> i32;
        fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
            StringSecurityDescriptor: *const u16,
            StringSDRevision: u32,
            SecurityDescriptor: *mut *mut c_void,
            SecurityDescriptorSize: *mut u32,
        ) -> i32;
    }

    #[repr(C)]
    struct SecurityAttributes {
        n_length: u32,
        lp_security_descriptor: *mut c_void,
        b_inherit_handle: i32,
    }

    #[repr(C)]
    struct SidAndAttributes {
        sid: *mut c_void,
        attributes: u32,
    }

    struct LocalMem(*mut c_void);

    impl Drop for LocalMem {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: Con trỏ được cấp bởi Win32 LocalAlloc (SDDL / ConvertSidToStringSidW).
                #[allow(unsafe_code)]
                unsafe {
                    let _ = LocalFree(self.0);
                }
            }
        }
    }

    /// Đọc SID chuỗi của người dùng hiện tại để dựng DACL chỉ cho phép `SYSTEM` và chính user đó.
    fn current_user_sid_string() -> Option<String> {
        let mut token: Handle = std::ptr::null_mut();
        // SAFETY: Truyền con trỏ stack hợp lệ `token`.
        #[allow(unsafe_code)]
        let ok = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) };
        if ok == 0 || token.is_null() {
            return None;
        }
        let _token_guard = PipeHandle(token);

        let mut needed = 0u32;
        // SAFETY: Lần gọi đầu với buffer null để lấy kích thước cần thiết.
        #[allow(unsafe_code)]
        unsafe {
            let _ = GetTokenInformation(
                token,
                TOKEN_USER_CLASS,
                std::ptr::null_mut(),
                0,
                &mut needed,
            );
        }
        if needed == 0 {
            return None;
        }
        let mut buf = vec![0u64; (needed as usize).div_ceil(8)];
        // SAFETY: `buf` căn chỉnh 8 byte và đủ chứa `needed` byte.
        #[allow(unsafe_code)]
        let ok = unsafe {
            GetTokenInformation(
                token,
                TOKEN_USER_CLASS,
                buf.as_mut_ptr().cast::<c_void>(),
                needed,
                &mut needed,
            )
        };
        if ok == 0 {
            return None;
        }
        // SAFETY: `TokenUser` bắt đầu bằng `SID_AND_ATTRIBUTES`.
        #[allow(unsafe_code)]
        let sid = unsafe { (*buf.as_ptr().cast::<SidAndAttributes>()).sid };
        if sid.is_null() {
            return None;
        }
        let mut str_sid: *mut u16 = std::ptr::null_mut();
        // SAFETY: `sid` hợp lệ trong thời gian sống của `buf`.
        #[allow(unsafe_code)]
        let ok = unsafe { ConvertSidToStringSidW(sid, &mut str_sid) };
        if ok == 0 || str_sid.is_null() {
            return None;
        }
        let _sid_mem = LocalMem(str_sid.cast::<c_void>());
        let mut len = 0usize;
        // SAFETY: `str_sid` là chuỗi UTF-16 kết thúc bằng NUL từ Win32.
        #[allow(unsafe_code)]
        unsafe {
            while *str_sid.add(len) != 0 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(str_sid, len);
            Some(String::from_utf16_lossy(slice))
        }
    }

    fn owner_only_security_descriptor() -> Option<LocalMem> {
        let user_sid = current_user_sid_string()?;
        // Chỉ cho phép SYSTEM (SY) và chính user SID hiện tại truy cập named pipe.
        let sddl = format!("D:P(A;;GA;;;SY)(A;;GA;;;{user_sid})");
        let wide = to_wide_nul(&sddl);
        let mut sd: *mut c_void = std::ptr::null_mut();
        // SAFETY: `wide` kết thúc bằng NUL, `sd` là con trỏ stack hợp lệ.
        #[allow(unsafe_code)]
        let ok = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                wide.as_ptr(),
                SDDL_REVISION_1,
                &mut sd,
                std::ptr::null_mut(),
            )
        };
        if ok == 0 || sd.is_null() {
            None
        } else {
            Some(LocalMem(sd))
        }
    }

    struct PipeHandle(Handle);

    // SAFETY: Win32 named pipe HANDLE được sở hữu duy nhất bởi một thread phục vụ tại một thời điểm.
    #[allow(unsafe_code)]
    unsafe impl Send for PipeHandle {}

    impl Drop for PipeHandle {
        fn drop(&mut self) {
            if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
                // SAFETY: `self.0` là HANDLE hợp lệ được cấp từ `CreateNamedPipeW`.
                #[allow(unsafe_code)]
                unsafe {
                    let _ = CloseHandle(self.0);
                }
            }
        }
    }

    fn to_wide_nul(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    fn current_session_id() -> Option<u32> {
        let mut session = 0u32;
        // SAFETY: Truyền con trỏ stack hợp lệ `session`.
        #[allow(unsafe_code)]
        let ok = unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) };
        (ok != 0).then_some(session)
    }

    pub fn default_pipe_name() -> String {
        let user: String = std::env::var("USERNAME")
            .unwrap_or_default()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
            .take(24)
            .collect();
        let session = current_session_id()
            .map(|id| format!("s{id}"))
            .unwrap_or_else(|| "default".to_string());
        if user.is_empty() {
            format!(r"\\.\pipe\nexoffice-single-instance-{session}")
        } else {
            format!(r"\\.\pipe\nexoffice-single-instance-{user}-{session}")
        }
    }

    fn try_create_first_pipe(pipe_name: &str) -> Result<PipeHandle, u32> {
        let wide = to_wide_nul(pipe_name);
        let sd_guard = owner_only_security_descriptor();
        let mut sa = SecurityAttributes {
            n_length: std::mem::size_of::<SecurityAttributes>() as u32,
            lp_security_descriptor: sd_guard.as_ref().map_or(std::ptr::null_mut(), |m| m.0),
            b_inherit_handle: 0,
        };
        let sa_ptr = if sd_guard.is_some() {
            (&mut sa as *mut SecurityAttributes).cast::<c_void>()
        } else {
            std::ptr::null_mut()
        };
        // SAFETY: Chuỗi `wide` kết thúc bằng NUL, `sa_ptr` (nếu có) và `sd_guard` sống hết lời gọi.
        #[allow(unsafe_code)]
        let handle = unsafe {
            CreateNamedPipeW(
                wide.as_ptr(),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                PIPE_UNLIMITED_INSTANCES,
                65536,
                65536,
                0,
                sa_ptr,
            )
        };
        if handle == INVALID_HANDLE_VALUE || handle.is_null() {
            // SAFETY: Đọc mã lỗi thread-local từ Win32.
            #[allow(unsafe_code)]
            Err(unsafe { GetLastError() })
        } else {
            Ok(PipeHandle(handle))
        }
    }

    fn send_to_existing(pipe_name: &str, files: &[PathBuf]) -> std::io::Result<()> {
        let wide = to_wide_nul(pipe_name);
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut file = loop {
            match std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(pipe_name)
            {
                Ok(f) => break f,
                Err(e)
                    if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32)
                        && Instant::now() < deadline =>
                {
                    // SAFETY: `wide` là tên pipe kết thúc NUL, timeout 1000ms.
                    #[allow(unsafe_code)]
                    unsafe {
                        let _ = WaitNamedPipeW(wide.as_ptr(), 1000);
                    }
                    std::thread::sleep(Duration::from_millis(25));
                }
                Err(e) => return Err(e),
            }
        };
        let payload = encode_message(files);
        file.write_all(payload.as_bytes())?;
        file.flush()?;
        let mut ack = String::new();
        std::io::BufReader::new(file).read_line(&mut ack)?;
        if ack.trim() == "ok" {
            Ok(())
        } else {
            Err(std::io::Error::other("Phiên bản đang chạy không xác nhận"))
        }
    }

    fn read_pipe_line(handle: Handle) -> Option<String> {
        let mut buf = Vec::new();
        let mut chunk = [0u8; 1024];
        loop {
            let mut read = 0u32;
            // SAFETY: `handle` là pipe đang kết nối, `chunk` là buffer hợp lệ dài 1024 byte.
            #[allow(unsafe_code)]
            let ok = unsafe {
                ReadFile(
                    handle,
                    chunk.as_mut_ptr(),
                    chunk.len() as u32,
                    &mut read,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 || read == 0 {
                break;
            }
            let slice = &chunk[..read as usize];
            if let Some(nl) = slice.iter().position(|&b| b == b'\n') {
                buf.extend_from_slice(&slice[..=nl]);
                break;
            }
            buf.extend_from_slice(slice);
            if buf.len() >= MAX_MESSAGE_BYTES {
                break;
            }
        }
        String::from_utf8(buf).ok()
    }

    fn write_pipe_all(handle: Handle, bytes: &[u8]) {
        let mut written = 0u32;
        // SAFETY: `handle` đang kết nối, `bytes` hợp lệ.
        #[allow(unsafe_code)]
        unsafe {
            let _ = WriteFile(
                handle,
                bytes.as_ptr(),
                bytes.len() as u32,
                &mut written,
                std::ptr::null_mut(),
            );
            let _ = FlushFileBuffers(handle);
        }
    }

    pub fn claim_pipe(pipe_name: &str, files: &[PathBuf]) -> Claim {
        for _ in 0..3 {
            match try_create_first_pipe(pipe_name) {
                Ok(pipe) => {
                    let (tx, rx) = mpsc::channel();
                    let ctx: Arc<OnceLock<egui::Context>> = Arc::default();
                    let ctx_clone = Arc::clone(&ctx);
                    let spawned = std::thread::Builder::new()
                        .name("nexoffice-single-instance".to_string())
                        .spawn(move || {
                            let pipe = pipe;
                            loop {
                                // SAFETY: `pipe.0` là HANDLE named pipe hợp lệ.
                                #[allow(unsafe_code)]
                                let connected = unsafe {
                                    ConnectNamedPipe(pipe.0, std::ptr::null_mut()) != 0
                                        || GetLastError() == ERROR_PIPE_CONNECTED
                                };
                                if !connected {
                                    std::thread::sleep(Duration::from_millis(50));
                                    continue;
                                }
                                if let Some(line) = read_pipe_line(pipe.0) {
                                    if let Some(msg) = decode_message(&line) {
                                        let _ = tx.send(Incoming::Open(msg));
                                        if let Some(egui_ctx) = ctx_clone.get() {
                                            egui_ctx.request_repaint();
                                        }
                                        write_pipe_all(pipe.0, b"ok\n");
                                    } else if let Some((method, param)) = decode_command(&line) {
                                        let (reply_tx, reply_rx) = mpsc::channel();
                                        let _ = tx.send(Incoming::Command(CommandRequest {
                                            method,
                                            param,
                                            reply: reply_tx,
                                        }));
                                        if let Some(egui_ctx) = ctx_clone.get() {
                                            egui_ctx.request_repaint();
                                        }
                                        let response = reply_rx
                                            .recv_timeout(Duration::from_secs(10))
                                            .unwrap_or_else(|_| {
                                                encode_error_response("gui_timeout")
                                            });
                                        write_pipe_all(pipe.0, response.as_bytes());
                                    }
                                }
                                // SAFETY: Ngắt kết nối client hiện tại để đón client tiếp theo.
                                #[allow(unsafe_code)]
                                unsafe {
                                    let _ = DisconnectNamedPipe(pipe.0);
                                }
                            }
                        });
                    return match spawned {
                        Ok(_) => Claim::Primary(Server { rx, ctx }),
                        Err(_) => Claim::Alone,
                    };
                }
                Err(ERROR_ACCESS_DENIED | ERROR_PIPE_BUSY) => {
                    if send_to_existing(pipe_name, files).is_ok() {
                        return Claim::HandedOff;
                    }
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(_) => return Claim::Alone,
            }
        }
        Claim::Alone
    }
}

pub fn claim(files: &[PathBuf]) -> Claim {
    #[cfg(target_os = "windows")]
    {
        let name = win_pipe::default_pipe_name();
        win_pipe::claim_pipe(&name, files)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = files;
        Claim::Alone
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_round_trip_handles_tabs_and_backslashes() {
        let input = vec![
            PathBuf::from(r"C:\Users\Khanh\Báo cáo\file.xlsx"),
            PathBuf::from(r"D:\Data\sheet\test.docx"),
        ];
        let encoded = encode_message(&input);
        let decoded = decode_message(&encoded);
        assert_eq!(
            decoded,
            Some(IncomingOpen {
                files: input,
                focus: true,
            })
        );
    }

    #[test]
    fn empty_open_requests_focus_without_files() {
        let encoded = encode_message(&[]);
        assert_eq!(
            decode_message(&encoded),
            Some(IncomingOpen {
                files: Vec::new(),
                focus: true,
            })
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn named_pipe_forwards_files_between_instances() {
        let pipe = format!(r"\\.\pipe\nexoffice-test-{}", std::process::id());
        let Claim::Primary(server) = win_pipe::claim_pipe(&pipe, &[]) else {
            assert!(false, "lần đầu phải giữ pipe chính");
            return;
        };
        let sent = vec![PathBuf::from(r"C:\Temp\demo.xlsx")];
        assert!(matches!(
            win_pipe::claim_pipe(&pipe, &sent),
            Claim::HandedOff
        ));
        let received = server.drain();
        assert_eq!(
            received,
            vec![Incoming::Open(IncomingOpen {
                files: sent,
                focus: true,
            })]
        );
    }
}
