//! Máy chủ MCP stdio (JSON-RPC 2.0) hợp nhất cho NexOffice:
//! - Bắt buộc `--automation-read-root` và `--automation-write-root` khi khởi chạy.
//! - Định tuyến các công cụ qua 4 tiền tố `sheet.*`, `deck.*`, `word.*`, `pdf.*` tới crate
//!   `mcp`/`automation` của từng engine, kèm `host.*` (kênh pipe cục bộ, 0 kết nối mạng).
//! - Từ chối mọi thao tác đọc/ghi ngoài root ở cả lớp cổng chung lẫn lớp engine.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use base64::Engine as _;
use craft_jsonrpc::{RpcError, error_response, process_legacy};
use craft_mcp_server::{Incoming, SUPPORTED_VERSIONS, read_message};
use pdfcraft_automation::file_access::{Access, AutomationRoots as PdfRoots};
use pdfcraft_automation::{
    Automation as PdfAutomation, Content as PdfContent, ToolDef as PdfToolDef,
};
use serde_json::{Value, json};

use crate::pipe;

const PARSE_ERROR: i64 = -32700;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const MAX_LINE_BYTES: usize = 16 * 1024 * 1024;

/// Tham số chạy lệnh `nexoffice-cli mcp`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct McpConfig {
    pub read_root: PathBuf,
    pub write_root: PathBuf,
    pub pipe_name: String,
    /// `--op-log <FILE>`: ghi nhật ký thao tác vào đúng file này (không truyền thì theo mặc định bên dưới).
    pub op_log: Option<PathBuf>,
    /// `--no-op-log`: tắt ghi nhật ký bất kể mọi mặc định và settings.
    pub op_log_off: bool,
}

/// Phân tích tham số sau `nexoffice-cli mcp ...`; bắt buộc có đủ read root & write root.
pub fn parse_mcp_args<I, S>(args: I) -> Result<McpConfig, String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut read_root: Option<PathBuf> = None;
    let mut write_root: Option<PathBuf> = None;
    let mut pipe_name: Option<String> = None;
    let mut op_log: Option<PathBuf> = None;
    let mut op_log_off = false;
    let mut iter = args.into_iter().map(|s| s.as_ref().to_string());
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--automation-read-root" => {
                let value = iter
                    .next()
                    .ok_or_else(|| "Thiếu đường dẫn sau `--automation-read-root`".to_string())?;
                read_root = Some(PathBuf::from(value));
            }
            "--automation-write-root" => {
                let value = iter
                    .next()
                    .ok_or_else(|| "Thiếu đường dẫn sau `--automation-write-root`".to_string())?;
                write_root = Some(PathBuf::from(value));
            }
            "--op-log" => {
                let value = iter
                    .next()
                    .ok_or_else(|| "Thiếu đường dẫn sau `--op-log`".to_string())?;
                op_log = Some(PathBuf::from(value));
            }
            "--no-op-log" => {
                op_log_off = true;
            }
            "--pipe" => {
                let value = iter
                    .next()
                    .ok_or_else(|| "Thiếu tên pipe sau `--pipe`".to_string())?;
                pipe_name = Some(value);
            }
            other if other.starts_with("--automation-read-root=") => {
                read_root = Some(PathBuf::from(
                    other.trim_start_matches("--automation-read-root="),
                ));
            }
            other if other.starts_with("--automation-write-root=") => {
                write_root = Some(PathBuf::from(
                    other.trim_start_matches("--automation-write-root="),
                ));
            }
            other if other.starts_with("--op-log=") => {
                op_log = Some(PathBuf::from(other.trim_start_matches("--op-log=")));
            }
            other if other.starts_with("--pipe=") => {
                pipe_name = Some(other.trim_start_matches("--pipe=").to_string());
            }
            other => {
                return Err(format!("Tham số không hợp lệ: `{other}`"));
            }
        }
    }

    let read_root = read_root
        .ok_or_else(|| "Thiếu tham số bắt buộc `--automation-read-root <THƯ_MỤC>`".to_string())?;
    let write_root = write_root
        .ok_or_else(|| "Thiếu tham số bắt buộc `--automation-write-root <THƯ_MỤC>`".to_string())?;
    Ok(McpConfig {
        read_root,
        write_root,
        pipe_name: pipe_name.unwrap_or_else(pipe::default_pipe_name),
        op_log,
        op_log_off,
    })
}

/// Máy chủ MCP hợp nhất giữ 4 backend headless có khóa root + thông tin pipe cục bộ.
pub struct UnifiedMcpServer {
    sheet: gridcraft_mcp::Headless,
    word: wordcraft_mcp::Headless,
    deck: deckcraft_mcp::Headless,
    pdf: PdfAutomation,
    guard_roots: Arc<PdfRoots>,
    read_root: PathBuf,
    write_root: PathBuf,
    pipe_name: String,
    op_log: Option<PathBuf>,
}

impl UnifiedMcpServer {
    pub fn new(config: McpConfig) -> Result<Self, String> {
        let guard_roots = PdfRoots::new(Some(&config.read_root), Some(&config.write_root))?
            .ok_or_else(|| "Cần cấu hình cả read root và write root".to_string())?;
        let sheet_roots = gridcraft_engine::file_access::AutomationRoots::new(
            Some(&config.read_root),
            Some(&config.write_root),
        )?;
        let word_roots = wordcraft_engine::file_access::AutomationRoots::new(
            Some(&config.read_root),
            Some(&config.write_root),
        )?;
        let deck_roots = deckcraft_engine::file_access::AutomationRoots::new(
            std::slice::from_ref(&config.read_root),
            std::slice::from_ref(&config.write_root),
        )?;

        let mut sheet = gridcraft_mcp::Headless::new().with_automation_roots(sheet_roots);
        sheet.session.new_workbook();
        let word = wordcraft_mcp::Headless::default().with_automation_roots(word_roots);
        let deck = deckcraft_mcp::Headless::with_document().with_automation_roots(deck_roots);
        let pdf = PdfAutomation::new().with_automation_roots(Some(Arc::clone(&guard_roots)));

        let op_log = resolve_op_log(&config);

        Ok(Self {
            sheet,
            word,
            deck,
            pdf,
            guard_roots,
            read_root: config.read_root,
            write_root: config.write_root,
            pipe_name: config.pipe_name,
            op_log,
        })
    }

    /// Đọc từng dòng JSON-RPC từ `input` và ghi phản hồi ra `output`.
    pub fn serve(
        &mut self,
        mut input: impl BufRead,
        mut output: impl Write,
    ) -> std::io::Result<()> {
        while let Some(incoming) = read_message(&mut input, MAX_LINE_BYTES)? {
            let reply = match incoming {
                Incoming::Line(line) => self.handle_line(&line),
                Incoming::Refused(reply) => Some(reply),
            };
            if let Some(reply) = reply {
                output.write_all(reply.as_bytes())?;
                output.write_all(b"\n")?;
                output.flush()?;
            }
        }
        Ok(())
    }

    /// Xử lý một dòng JSON-RPC đơn lẻ.
    pub fn handle_line(&mut self, line: &str) -> Option<String> {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return None;
        }
        let reply = match serde_json::from_str::<Value>(trimmed) {
            Ok(msg) => self.handle(&msg),
            Err(e) => Some(error_response(
                Value::Null,
                RpcError::new(PARSE_ERROR, format!("parse error: {e}")),
            )),
        };
        reply.map(|v| v.to_string())
    }

    pub fn handle(&mut self, msg: &Value) -> Option<Value> {
        process_legacy(
            msg,
            |req| {
                let params = req.params.cloned().unwrap_or(Value::Null);
                self.dispatch(req.method, &params)
                    .map_err(|(code, message)| RpcError::new(code, message))
            },
            |_| {},
        )
    }

    fn dispatch(&mut self, method: &str, params: &Value) -> Result<Value, (i64, String)> {
        match method {
            "initialize" => {
                let asked = params.get("protocolVersion").and_then(Value::as_str);
                let version = asked
                    .filter(|v| SUPPORTED_VERSIONS.contains(v))
                    .unwrap_or(SUPPORTED_VERSIONS[0]);
                Ok(json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": {
                        "name": "nexoffice-cli",
                        "title": "NexOffice MCP",
                        "version": env!("CARGO_PKG_VERSION")
                    },
                    "instructions": "NexOffice unified MCP server. Prefix tools with sheet., deck., word., pdf., or host.*."
                }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({ "tools": self.tool_list() })),
            "tools/call" => {
                let name = params
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or((INVALID_PARAMS, "tools/call requires `name`".to_string()))?;
                let args = params
                    .get("arguments")
                    .cloned()
                    .filter(|v| !v.is_null())
                    .unwrap_or_else(|| json!({}));
                if !args.is_object() {
                    return Err((
                        INVALID_PARAMS,
                        "tools/call `arguments` must be a JSON object".to_string(),
                    ));
                }
                Ok(self.call_tool(name, &args))
            }
            other if other.starts_with("notifications/") => Ok(Value::Null),
            other => Err((METHOD_NOT_FOUND, format!("unknown method `{other}`"))),
        }
    }

    pub fn tool_list(&self) -> Vec<Value> {
        let mut out = Vec::new();
        for mut def in gridcraft_mcp::tool_definitions() {
            prefix_tool(&mut def, "sheet");
            out.push(def);
        }
        for mut def in deckcraft_mcp::tool_definitions() {
            prefix_tool(&mut def, "deck");
            out.push(def);
        }
        if let Value::Array(items) = wordcraft_mcp::tools::tool_definitions() {
            for mut def in items {
                prefix_tool(&mut def, "word");
                out.push(def);
            }
        }
        for def in pdfcraft_automation::tools() {
            out.push(pdf_tool_json(&def));
        }
        out.push(json!({
            "name": "host.roots",
            "title": "Automation roots",
            "description": "Report the configured automation read/write root folders and local pipe channel.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false },
            "annotations": { "title": "Automation roots", "readOnlyHint": true, "openWorldHint": false }
        }));
        out.push(json!({
            "name": "host.open_in_app",
            "title": "Open in running NexOffice window",
            "description": "Send a file inside --automation-read-root to the running NexOffice.exe via local Windows Named Pipe.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "File path inside --automation-read-root" }
                },
                "required": ["path"],
                "additionalProperties": false
            },
            "annotations": { "title": "Open in running NexOffice window", "readOnlyHint": true, "openWorldHint": false }
        }));
        out.push(json!({
            "name": "host.active_document",
            "title": "Active document in running NexOffice window",
            "description": "Report the document currently open in running NexOffice.exe (kind, title, path, dirty) via local Named Pipe.",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false },
            "annotations": { "title": "Active document in running NexOffice window", "readOnlyHint": true, "openWorldHint": false }
        }));
        out.push(json!({
            "name": "host.read_active",
            "title": "Read text of the open document",
            "description": "Return a bounded text hint of the document currently open in running NexOffice.exe (word body, sheet selection, deck slide, or pdf page text when supported).",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false },
            "annotations": { "title": "Read text of the open document", "readOnlyHint": true, "openWorldHint": false }
        }));
        out.push(json!({
            "name": "host.active_outline",
            "title": "Outline of the open document",
            "description": "Return a bounded structural outline of the document currently open in running NexOffice.exe (paragraph previews, sheet names, slide titles, or page count when supported).",
            "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false },
            "annotations": { "title": "Outline of the open document", "readOnlyHint": true, "openWorldHint": false }
        }));
        out.push(json!({
            "name": "host.search_active",
            "title": "Search inside the open document",
            "description": "Search the document currently open in running NexOffice.exe by keyword; returns bounded hits with locations and short excerpts.",
            "inputSchema": {
                "type": "object",
                "properties": { "query": { "type": "string", "description": "Keyword or phrase to find" } },
                "required": ["query"],
                "additionalProperties": false
            },
            "annotations": { "title": "Search inside the open document", "readOnlyHint": true, "openWorldHint": false }
        }));
        out
    }

    pub fn call_tool(&mut self, name: &str, args: &Value) -> Value {
        let result = self.call_tool_inner(name, args);
        self.append_op_log(name, args, &result);
        result
    }

    fn call_tool_inner(&mut self, name: &str, args: &Value) -> Value {
        if let Err(reason) = self.enforce_tool_roots(name, args) {
            return error_result(reason);
        }

        if let Some(inner) = name.strip_prefix("sheet.") {
            return gridcraft_mcp::call_tool(&mut self.sheet, inner, args).to_value();
        }
        if let Some(inner) = name.strip_prefix("deck.") {
            return deckcraft_mcp::call_tool(&mut self.deck, inner, args).to_value();
        }
        if let Some(inner) = name.strip_prefix("word.") {
            return wordcraft_mcp::tools::call_tool(&mut self.word, inner, args).to_value();
        }
        if let Some(inner) = name.strip_prefix("pdf.") {
            return match self.pdf.call(inner, args) {
                Ok(content) => pdf_call_result(content),
                Err(err) => error_result(err.to_string()),
            };
        }
        match name {
            "host.roots" => text_json_result(&json!({
                "read_root": self.read_root.to_string_lossy(),
                "write_root": self.write_root.to_string_lossy(),
                "pipe": self.pipe_name,
            })),
            "host.open_in_app" => {
                let Some(path_str) = args.get("path").and_then(Value::as_str) else {
                    return error_result("host.open_in_app requires string `path`".to_string());
                };
                if let Err(e) = self.guard_roots.check(path_str, Access::Read) {
                    return error_result(e);
                }
                let abs = std::path::absolute(Path::new(path_str))
                    .unwrap_or_else(|_| PathBuf::from(path_str));
                match pipe::send_open_to_pipe(&self.pipe_name, std::slice::from_ref(&abs)) {
                    Ok(()) => text_json_result(&json!({ "opened": abs.to_string_lossy() })),
                    Err(e) => error_result(e),
                }
            }
            "host.active_document" => {
                match pipe::call_host_command(&self.pipe_name, "active_document") {
                    Ok(pipe::HostReply::Active {
                        kind,
                        title,
                        path,
                        dirty,
                    }) => text_json_result(&json!({
                        "kind": kind,
                        "title": title,
                        "path": path.map(|p| p.to_string_lossy().into_owned()),
                        "dirty": dirty,
                    })),
                    Ok(_) => error_result("Unexpected reply from NexOffice window".to_string()),
                    Err(e) => error_result(e),
                }
            }
            "host.read_active" => match pipe::call_host_command(&self.pipe_name, "read_active") {
                Ok(pipe::HostReply::Text(text)) => text_json_result(&json!({ "text": text })),
                Ok(_) => error_result("Unexpected reply from NexOffice window".to_string()),
                Err(e) => error_result(e),
            },
            "host.active_outline" => {
                match pipe::call_host_command(&self.pipe_name, "active_outline") {
                    Ok(pipe::HostReply::Text(text)) => {
                        text_json_result(&json!({ "outline": text }))
                    }
                    Ok(_) => error_result("Unexpected reply from NexOffice window".to_string()),
                    Err(e) => error_result(e),
                }
            }
            "host.search_active" => {
                let Some(query) = args.get("query").and_then(Value::as_str) else {
                    return error_result("host.search_active requires string `query`".to_string());
                };
                match pipe::call_host_command_param(&self.pipe_name, "search_active", query) {
                    Ok(pipe::HostReply::Text(text)) => text_json_result(&json!({ "hits": text })),
                    Ok(_) => error_result("Unexpected reply from NexOffice window".to_string()),
                    Err(e) => error_result(e),
                }
            }
            _ => error_result(format!(
                "Unknown tool `{name}`: use prefix `sheet.`, `deck.`, `word.`, `pdf.`, or `host.`"
            )),
        }
    }

    /// Ghi một dòng nhật ký JSONL cho mỗi tool call (chỉ khi nhật ký bật): thời gian,
    /// tên tool, các đường dẫn liên quan và kết quả ok/err rút gọn. Không ghi nội dung
    /// tài liệu; lỗi ghi bị bỏ qua để không phá tool call.
    fn append_op_log(&self, name: &str, args: &Value, result: &Value) {
        let Some(path) = &self.op_log else { return };
        let mut paths: Vec<&str> = Vec::new();
        if let Some(obj) = args.as_object() {
            for key in [
                "path",
                "output",
                "destination",
                "target",
                "file",
                "pdf",
                "folder",
                "source",
                "src",
            ] {
                if let Some(p) = obj.get(key).and_then(Value::as_str) {
                    paths.push(p);
                }
            }
            for key in ["files", "paths"] {
                if let Some(arr) = obj.get(key).and_then(Value::as_array) {
                    for item in arr {
                        if let Some(p) = item.as_str() {
                            paths.push(p);
                        }
                    }
                }
            }
        }
        let ok = result.get("isError").and_then(Value::as_bool) != Some(true);
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let line = json!({ "ts": ts, "tool": name, "ok": ok, "paths": paths });
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(file, "{line}");
        }
    }

    /// Kiểm tra phòng vệ đường dẫn đọc/ghi ở cổng thống nhất trước khi định tuyến vào từng engine.
    fn enforce_tool_roots(&self, name: &str, args: &Value) -> Result<(), String> {
        let Some(obj) = args.as_object() else {
            return Ok(());
        };
        let is_write_tool = is_write_operation(name);
        for key in ["path", "output", "destination", "target", "file", "pdf"] {
            if let Some(p) = obj.get(key).and_then(Value::as_str) {
                let access = if is_write_tool || key != "path" {
                    Access::Write
                } else {
                    Access::Read
                };
                self.guard_roots.check(p, access)?;
            }
        }
        for key in ["folder", "source", "src"] {
            if let Some(p) = obj.get(key).and_then(Value::as_str) {
                self.guard_roots.check(p, Access::Read)?;
            }
        }
        for key in ["files", "paths"] {
            if let Some(arr) = obj.get(key).and_then(Value::as_array) {
                for item in arr {
                    if let Some(p) = item.as_str() {
                        self.guard_roots.check(p, Access::Read)?;
                    }
                }
            }
        }
        if let Some(nested) = obj.get("params") {
            let nested_cmd = obj.get("command").and_then(Value::as_str).unwrap_or(name);
            self.enforce_tool_roots(nested_cmd, nested)?;
        }
        Ok(())
    }
}

fn is_write_operation(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("save")
        || lower.contains("export")
        || lower.contains("write")
        || lower.contains("split")
        || lower.contains("combine")
        || lower.contains("extract")
        || lower.contains("render")
}

fn prefix_tool(def: &mut Value, prefix: &str) {
    if let Some(name) = def.get("name").and_then(Value::as_str).map(str::to_string) {
        def["name"] = json!(format!("{prefix}.{name}"));
    }
}

fn pdf_tool_json(t: &PdfToolDef) -> Value {
    json!({
        "name": format!("pdf.{}", t.name),
        "title": t.title,
        "description": t.description,
        "inputSchema": t.input_schema,
        "annotations": {
            "title": t.title,
            "readOnlyHint": t.read_only,
            "destructiveHint": t.destructive,
            "openWorldHint": false
        }
    })
}

/// Quyết định vị trí nhật ký: cờ `--no-op-log` tắt hẳn; `--op-log` thắng; ngược lại tôn trọng
/// công tắc `mcp_op_log` trong settings.json của GUI (nếu tắt thì không ghi); cuối cùng mặc
/// định ghi vào `<write_root>/nexoffice-mcp-log.jsonl`.
fn resolve_op_log(config: &McpConfig) -> Option<PathBuf> {
    if config.op_log_off {
        return None;
    }
    if let Some(path) = &config.op_log {
        return Some(path.clone());
    }
    if settings_disable_op_log() {
        return None;
    }
    Some(config.write_root.join("nexoffice-mcp-log.jsonl"))
}

/// `true` khi settings.json của GUI đặt `mcp_op_log` là `false` (đọc tối thiểu bằng serde_json).
fn settings_disable_op_log() -> bool {
    let Some(dir) = log_data_dir() else {
        return false;
    };
    let Ok(text) = std::fs::read_to_string(dir.join("settings.json")) else {
        return false;
    };
    serde_json::from_str::<Value>(&text)
        .ok()
        .and_then(|v| v.get("mcp_op_log").and_then(Value::as_bool))
        == Some(false)
}

// shortcut: tự suy thư mục dữ liệu thay vì dùng `nexoffice_host::default_data_dir`
// (CLI không phụ thuộc crate host); nâng cấp khi CLI cần thêm dữ liệu dùng chung.
fn log_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("APPDATA"))
            .map(|base| PathBuf::from(base).join("NexOffice"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .or_else(|| std::env::var_os("HOME"))
            .map(|base| PathBuf::from(base).join("nexoffice"))
    }
}

fn pdf_call_result(content: Vec<PdfContent>) -> Value {
    let blocks: Vec<Value> = content
        .into_iter()
        .map(|item| match item {
            PdfContent::Json(v) => json!({
                "type": "text",
                "text": serde_json::to_string_pretty(&v).unwrap_or_default()
            }),
            PdfContent::Png { data, .. } => json!({
                "type": "image",
                "mimeType": "image/png",
                "data": base64::engine::general_purpose::STANDARD.encode(data)
            }),
        })
        .collect();
    json!({ "content": blocks, "isError": false })
}

fn text_json_result(v: &Value) -> Value {
    json!({
        "content": [{ "type": "text", "text": serde_json::to_string_pretty(v).unwrap_or_default() }],
        "isError": false
    })
}

fn error_result(msg: String) -> Value {
    json!({
        "content": [{ "type": "text", "text": msg }],
        "isError": true
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TestDir(PathBuf);

    impl TestDir {
        fn new(prefix: &str) -> Result<Self, String> {
            static SEQ: AtomicU64 = AtomicU64::new(0);
            let id = SEQ.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!("{prefix}-{}-{id}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
            Ok(Self(path))
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn rpc_call(
        server: &mut UnifiedMcpServer,
        id: i64,
        name: &str,
        args: Value,
    ) -> Result<Value, String> {
        let line = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": "tools/call",
            "params": { "name": name, "arguments": args }
        })
        .to_string();
        let reply_str = server
            .handle_line(&line)
            .ok_or_else(|| "missing JSON-RPC response".to_string())?;
        let reply: Value = serde_json::from_str(&reply_str).map_err(|e| e.to_string())?;
        if let Some(err) = reply.get("error") {
            return Err(format!("JSON-RPC error: {err}"));
        }
        Ok(reply["result"].clone())
    }

    #[test]
    fn parse_args_requires_read_and_write_roots() {
        assert!(parse_mcp_args(["--automation-read-root", "."]).is_err());
        assert!(parse_mcp_args(["--automation-write-root", "."]).is_err());
        let ok = parse_mcp_args([
            "--automation-read-root",
            "r",
            "--automation-write-root",
            "w",
        ]);
        assert!(ok.is_ok());
    }

    #[test]
    fn routes_all_four_prefixes_and_rejects_outside_roots() -> Result<(), String> {
        let root = TestDir::new("nexoffice-mcp")?;
        let read_dir = root.path().join("read");
        let write_dir = root.path().join("write");
        let outside_dir = root.path().join("outside");
        std::fs::create_dir_all(&read_dir).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&write_dir).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(&outside_dir).map_err(|e| e.to_string())?;

        let outside_file = outside_dir.join("secret.txt");
        std::fs::write(&outside_file, b"secret").map_err(|e| e.to_string())?;

        let mut server = UnifiedMcpServer::new(McpConfig {
            read_root: read_dir.clone(),
            write_root: write_dir.clone(),
            pipe_name: String::new(),
            op_log: None,
            op_log_off: true,
        })?;

        let list_reply = server
            .handle_line(&json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}).to_string())
            .ok_or_else(|| "missing tools/list".to_string())?;
        let list_json: Value = serde_json::from_str(&list_reply).map_err(|e| e.to_string())?;
        let names: Vec<String> = list_json["result"]["tools"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|t| t["name"].as_str().map(str::to_string))
            .collect();
        for required_prefix in ["sheet.", "deck.", "word.", "pdf.", "host."] {
            assert!(
                names.iter().any(|n| n.starts_with(required_prefix)),
                "missing prefix {required_prefix}"
            );
        }

        // Gọi thành công đủ 4 tiền tố qua JSON-RPC stdio handler:
        let sheet_res = rpc_call(&mut server, 2, "sheet.list_windows", json!({}))?;
        assert_eq!(
            sheet_res["isError"], false,
            "sheet call failed: {sheet_res}"
        );

        let deck_res = rpc_call(&mut server, 3, "deck.inspect_document", json!({}))?;
        assert_eq!(deck_res["isError"], false, "deck call failed: {deck_res}");

        let word_res = rpc_call(
            &mut server,
            4,
            "word.list_commands",
            json!({"query": "bold"}),
        )?;
        assert_eq!(word_res["isError"], false, "word call failed: {word_res}");

        let pdf_res = rpc_call(&mut server, 5, "pdf.command_list", json!({}))?;
        assert_eq!(pdf_res["isError"], false, "pdf call failed: {pdf_res}");

        // Từ chối đọc ngoài read_root và ghi ngoài write_root:
        let bad_read = rpc_call(
            &mut server,
            6,
            "pdf.doc_open",
            json!({ "path": outside_file.to_string_lossy() }),
        )?;
        assert_eq!(bad_read["isError"], true);

        let bad_write = rpc_call(
            &mut server,
            7,
            "sheet.save_workbook",
            json!({ "path": outside_dir.join("out.xlsx").to_string_lossy() }),
        )?;
        assert_eq!(bad_write["isError"], true);

        let bad_pipe = rpc_call(
            &mut server,
            8,
            "host.open_in_app",
            json!({ "path": outside_file.to_string_lossy() }),
        )?;
        assert_eq!(bad_pipe["isError"], true);

        Ok(())
    }
}
