//! Lưu trữ danh sách tệp gần đây và phiên làm việc (các tab đang mở) dưới dạng JSON.
//! Tự tuần tự hóa/giải mã JSON bằng `std` để không phải thêm phụ thuộc mới vào `Cargo.lock`.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub const MAX_RECENT_FILES: usize = 20;
const RECENT_FILE_NAME: &str = "recent_files.json";
const SESSION_FILE_NAME: &str = "session.json";
const SETTINGS_FILE_NAME: &str = "settings.json";
const FOLDERS_FILE_NAME: &str = "folders.txt";
const PINNED_FILES_NAME: &str = "pinned_files.txt";

/// Lựa chọn ngôn ngữ giao diện toàn cục của NexOffice.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HostLanguage {
    #[default]
    Auto,
    En,
    Vi,
}

impl HostLanguage {
    pub fn as_pref(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::En => "en",
            Self::Vi => "vi",
        }
    }

    pub fn from_pref(pref: &str) -> Self {
        let head = pref
            .trim()
            .split(['-', '_'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        match head.as_str() {
            "vi" => Self::Vi,
            "en" => Self::En,
            _ => Self::Auto,
        }
    }

    /// Phân giải thành mã ngôn ngữ thực tế (`"vi"` hoặc `"en"`), tự dò theo hệ điều hành khi `Auto`.
    pub fn effective(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Vi => "vi",
            Self::Auto => resolve_system_language_for_tag(sys_locale::get_locale().as_deref()),
        }
    }
}

/// Phân giải thẻ ngôn ngữ BCP 47 hệ thống thành `"vi"` hoặc `"en"`.
pub fn resolve_system_language_for_tag(tag: Option<&str>) -> &'static str {
    let Some(raw) = tag else {
        return "en";
    };
    let head = raw
        .trim()
        .split(['-', '_', '.'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if head == "vi" { "vi" } else { "en" }
}

/// Lựa chọn giao diện Sáng / Tối / Theo hệ thống.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HostTheme {
    #[default]
    System,
    Light,
    Dark,
}

impl HostTheme {
    pub fn as_pref(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn from_pref(pref: &str) -> Self {
        match pref.trim().to_ascii_lowercase().as_str() {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }
}

/// Lựa chọn phông chữ cho giao diện ngoài (thanh tab, Trang chủ, Cài đặt, menu).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HostUiFont {
    #[default]
    Inter,
    SegoeUi,
    Arial,
    Tahoma,
    System,
}

impl HostUiFont {
    pub const ALL: [Self; 5] = [
        Self::Inter,
        Self::SegoeUi,
        Self::Arial,
        Self::Tahoma,
        Self::System,
    ];

    pub fn as_pref(self) -> &'static str {
        match self {
            Self::Inter => "inter",
            Self::SegoeUi => "segoe-ui",
            Self::Arial => "arial",
            Self::Tahoma => "tahoma",
            Self::System => "system",
        }
    }

    pub fn from_pref(pref: &str) -> Self {
        match pref.trim().to_ascii_lowercase().as_str() {
            "segoe-ui" | "segoeui" => Self::SegoeUi,
            "arial" => Self::Arial,
            "tahoma" => Self::Tahoma,
            "system" => Self::System,
            _ => Self::Inter,
        }
    }

    pub fn label(self, is_en: bool) -> &'static str {
        match self {
            Self::Inter => {
                if is_en {
                    "Inter (Built-in, Multilingual)"
                } else {
                    "Inter (Nhúng sẵn, chuẩn Tiếng Việt)"
                }
            }
            Self::SegoeUi => "Segoe UI (Windows)",
            Self::Arial => "Arial (Windows)",
            Self::Tahoma => "Tahoma (Windows)",
            Self::System => {
                if is_en {
                    "System Default"
                } else {
                    "Mặc định hệ thống"
                }
            }
        }
    }
}

/// Tỉ lệ cỡ chữ giao diện ngoài.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HostUiScale {
    Small,
    #[default]
    Normal,
    Large,
}

impl HostUiScale {
    pub const ALL: [Self; 3] = [Self::Small, Self::Normal, Self::Large];

    pub fn as_pref(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Normal => "normal",
            Self::Large => "large",
        }
    }

    pub fn from_pref(pref: &str) -> Self {
        match pref.trim().to_ascii_lowercase().as_str() {
            "small" => Self::Small,
            "large" => Self::Large,
            _ => Self::Normal,
        }
    }

    pub fn factor(self) -> f32 {
        match self {
            Self::Small => 0.94,
            Self::Normal => 1.0,
            Self::Large => 1.12,
        }
    }

    pub fn label(self, is_en: bool) -> &'static str {
        match self {
            Self::Small => {
                if is_en {
                    "Small (94%)"
                } else {
                    "Nhỏ (94%)"
                }
            }
            Self::Normal => {
                if is_en {
                    "Default (100%)"
                } else {
                    "Chuẩn (100%)"
                }
            }
            Self::Large => {
                if is_en {
                    "Large (112%)"
                } else {
                    "Lớn (112%)"
                }
            }
        }
    }
}

/// Mục hiển thị mặc định khi mở Trang chủ.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HomeStart {
    #[default]
    Recent,
    FirstFolder,
}

impl HomeStart {
    pub fn as_pref(self) -> &'static str {
        match self {
            Self::Recent => "recent",
            Self::FirstFolder => "first-folder",
        }
    }

    pub fn from_pref(pref: &str) -> Self {
        match pref.trim().to_ascii_lowercase().as_str() {
            "first-folder" | "folder" => Self::FirstFolder,
            _ => Self::Recent,
        }
    }
}

/// Chế độ hiển thị mặc định của danh sách tài liệu trên Trang chủ.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HomeViewPref {
    #[default]
    Grid,
    List,
}

impl HomeViewPref {
    pub fn as_pref(self) -> &'static str {
        match self {
            Self::Grid => "grid",
            Self::List => "list",
        }
    }

    pub fn from_pref(pref: &str) -> Self {
        match pref.trim().to_ascii_lowercase().as_str() {
            "list" => Self::List,
            _ => Self::Grid,
        }
    }
}

/// Chế độ màu cho vùng nội dung bên trong 4 app con (Word, Excel, PowerPoint, PDF).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ModuleThemePref {
    #[default]
    SyncHost,
    Light,
    Dark,
    Independent,
}

impl ModuleThemePref {
    pub fn as_pref(self) -> &'static str {
        match self {
            Self::SyncHost => "sync",
            Self::Light => "light",
            Self::Dark => "dark",
            Self::Independent => "independent",
        }
    }

    pub fn from_pref(pref: &str) -> Self {
        match pref.trim().to_ascii_lowercase().as_str() {
            "light" => Self::Light,
            "dark" => Self::Dark,
            "independent" | "custom" => Self::Independent,
            _ => Self::SyncHost,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostSettings {
    pub language: HostLanguage,
    pub theme: HostTheme,
    pub module_theme: ModuleThemePref,
    pub ui_font: HostUiFont,
    pub ui_scale: HostUiScale,
    pub restore_session: bool,
    pub home_start: HomeStart,
    pub home_view: HomeViewPref,
    pub show_file_path: bool,
    pub mcp_op_log: bool,
}

impl Default for HostSettings {
    fn default() -> Self {
        Self {
            language: HostLanguage::Auto,
            theme: HostTheme::System,
            module_theme: ModuleThemePref::SyncHost,
            ui_font: HostUiFont::Inter,
            ui_scale: HostUiScale::Normal,
            restore_session: true,
            home_start: HomeStart::Recent,
            home_view: HomeViewPref::Grid,
            show_file_path: false,
            mcp_op_log: true,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RecentFiles {
    pub paths: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionSnapshot {
    pub tabs: Vec<PathBuf>,
    pub active_index: usize,
}

/// Thư mục dữ liệu ứng dụng mặc định (`%LOCALAPPDATA%\NexOffice` trên Windows).
pub fn default_data_dir() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("LOCALAPPDATA")
            .or_else(|| std::env::var_os("APPDATA"))
            .filter(|v| !v.is_empty())
            .map(|base| PathBuf::from(base).join("NexOffice"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::env::var_os("XDG_DATA_HOME")
            .filter(|v| !v.is_empty())
            .map(|base| PathBuf::from(base).join("nexoffice"))
            .or_else(|| {
                std::env::var_os("HOME")
                    .filter(|v| !v.is_empty())
                    .map(|home| {
                        PathBuf::from(home)
                            .join(".local")
                            .join("share")
                            .join("nexoffice")
                    })
            })
    }
}

/// Thêm `path` vào đầu danh sách gần đây, loại trùng và giới hạn `MAX_RECENT_FILES`.
pub fn record_recent_path(recent: &mut Vec<PathBuf>, path: &Path) {
    if path.as_os_str().is_empty() {
        return;
    }
    recent.retain(|p| p != path);
    recent.insert(0, path.to_path_buf());
    recent.truncate(MAX_RECENT_FILES);
}

pub fn load_recent_from(dir: &Path) -> Vec<PathBuf> {
    let path = dir.join(RECENT_FILE_NAME);
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    parse_recent_json(&text)
        .map(|mut r| {
            r.paths.truncate(MAX_RECENT_FILES);
            r.paths
        })
        .unwrap_or_default()
}

pub fn save_recent_to(dir: &Path, paths: &[PathBuf]) -> Result<(), String> {
    let limited: Vec<PathBuf> = paths.iter().take(MAX_RECENT_FILES).cloned().collect();
    let json = encode_recent_json(&limited);
    write_text_atomic(&dir.join(RECENT_FILE_NAME), &json)
}

pub fn load_session_from(dir: &Path) -> SessionSnapshot {
    let path = dir.join(SESSION_FILE_NAME);
    let Ok(text) = std::fs::read_to_string(path) else {
        return SessionSnapshot::default();
    };
    parse_session_json(&text).unwrap_or_default()
}

pub fn save_session_to(dir: &Path, session: &SessionSnapshot) -> Result<(), String> {
    let json = encode_session_json(session);
    write_text_atomic(&dir.join(SESSION_FILE_NAME), &json)
}

pub fn load_settings_from(dir: &Path) -> HostSettings {
    let path = dir.join(SETTINGS_FILE_NAME);
    let Ok(text) = std::fs::read_to_string(path) else {
        return HostSettings::default();
    };
    parse_settings_json(&text).unwrap_or_default()
}

pub fn save_settings_to(dir: &Path, settings: &HostSettings) -> Result<(), String> {
    let json = encode_settings_json(settings);
    write_text_atomic(&dir.join(SETTINGS_FILE_NAME), &json)
}

/// Đọc danh sách đường dẫn (mỗi dòng một mục, loại trùng) từ tệp văn bản trong thư mục dữ liệu.
fn load_lines_file(dir: &Path, name: &str) -> Vec<PathBuf> {
    let Ok(text) = std::fs::read_to_string(dir.join(name)) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim().trim_start_matches('\u{feff}');
        if trimmed.is_empty() {
            continue;
        }
        let candidate = PathBuf::from(trimmed);
        if !out.contains(&candidate) {
            out.push(candidate);
        }
    }
    out
}

fn save_lines_file(dir: &Path, name: &str, items: &[PathBuf]) -> std::io::Result<()> {
    let mut text = String::new();
    for item in items {
        if !item.as_os_str().is_empty() {
            let _ = writeln!(text, "{}", item.to_string_lossy());
        }
    }
    write_text_atomic(&dir.join(name), &text).map_err(std::io::Error::other)
}

/// Đọc danh sách thư mục đã ghim từ `folders.txt` (mỗi dòng một đường dẫn).
pub fn load_folders(dir: &Path) -> Vec<PathBuf> {
    load_lines_file(dir, FOLDERS_FILE_NAME)
}

/// Lưu danh sách thư mục đã ghim ra `folders.txt` (mỗi dòng một đường dẫn).
pub fn save_folders(dir: &Path, folders: &[PathBuf]) -> std::io::Result<()> {
    save_lines_file(dir, FOLDERS_FILE_NAME, folders)
}

/// Đọc danh sách tệp đã ghim trên Trang chủ từ `pinned_files.txt`.
pub fn load_pinned_files(dir: &Path) -> Vec<PathBuf> {
    load_lines_file(dir, PINNED_FILES_NAME)
}

/// Lưu danh sách tệp đã ghim trên Trang chủ ra `pinned_files.txt`.
pub fn save_pinned_files(dir: &Path, pinned: &[PathBuf]) -> std::io::Result<()> {
    save_lines_file(dir, PINNED_FILES_NAME, pinned)
}

pub fn encode_recent_json(paths: &[PathBuf]) -> String {
    let mut out = String::from("{\n  \"paths\": [");
    encode_path_array(&mut out, paths);
    out.push_str("\n  ]\n}\n");
    out
}

pub fn encode_session_json(session: &SessionSnapshot) -> String {
    let mut out = String::from("{\n  \"tabs\": [");
    encode_path_array(&mut out, &session.tabs);
    let _ = write!(
        out,
        "\n  ],\n  \"active_index\": {}\n}}\n",
        session.active_index
    );
    out
}

pub fn encode_settings_json(settings: &HostSettings) -> String {
    let mut out = String::from("{\n  \"language\": ");
    push_json_string(&mut out, settings.language.as_pref());
    out.push_str(",\n  \"theme\": ");
    push_json_string(&mut out, settings.theme.as_pref());
    out.push_str(",\n  \"module_theme\": ");
    push_json_string(&mut out, settings.module_theme.as_pref());
    out.push_str(",\n  \"ui_font\": ");
    push_json_string(&mut out, settings.ui_font.as_pref());
    out.push_str(",\n  \"ui_scale\": ");
    push_json_string(&mut out, settings.ui_scale.as_pref());
    let _ = write!(
        out,
        ",\n  \"restore_session\": {}",
        if settings.restore_session {
            "true"
        } else {
            "false"
        }
    );
    out.push_str(",\n  \"home_start\": ");
    push_json_string(&mut out, settings.home_start.as_pref());
    out.push_str(",\n  \"home_view\": ");
    push_json_string(&mut out, settings.home_view.as_pref());
    let _ = write!(
        out,
        ",\n  \"show_file_path\": {}",
        if settings.show_file_path {
            "true"
        } else {
            "false"
        }
    );
    let _ = write!(
        out,
        ",\n  \"mcp_op_log\": {}",
        if settings.mcp_op_log { "true" } else { "false" }
    );
    out.push_str("\n}\n");
    out
}

fn encode_path_array(out: &mut String, paths: &[PathBuf]) {
    for (idx, path) in paths.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str("\n    ");
        push_json_string(out, &path.to_string_lossy());
    }
}

pub fn push_json_string(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

pub fn parse_recent_json(input: &str) -> Option<RecentFiles> {
    let mut p = JsonParser::new(input);
    let mut paths: Option<Vec<PathBuf>> = None;
    p.parse_object(|key, parser| {
        if key == "paths" {
            paths = Some(
                parser
                    .parse_string_array()?
                    .into_iter()
                    .map(PathBuf::from)
                    .collect(),
            );
        } else {
            parser.skip_value()?;
        }
        Some(())
    })?;
    Some(RecentFiles {
        paths: paths.unwrap_or_default(),
    })
}

pub fn parse_session_json(input: &str) -> Option<SessionSnapshot> {
    let mut p = JsonParser::new(input);
    let mut tabs: Option<Vec<PathBuf>> = None;
    let mut active_index: Option<usize> = None;
    p.parse_object(|key, parser| {
        match key.as_str() {
            "tabs" => {
                tabs = Some(
                    parser
                        .parse_string_array()?
                        .into_iter()
                        .map(PathBuf::from)
                        .collect(),
                );
            }
            "active_index" => {
                active_index = Some(parser.parse_usize()?);
            }
            _ => parser.skip_value()?,
        }
        Some(())
    })?;
    Some(SessionSnapshot {
        tabs: tabs.unwrap_or_default(),
        active_index: active_index.unwrap_or(0),
    })
}

pub fn parse_settings_json(input: &str) -> Option<HostSettings> {
    let mut p = JsonParser::new(input);
    let mut settings = HostSettings::default();
    p.parse_object(|key, parser| {
        match key.as_str() {
            "language" => {
                settings.language = HostLanguage::from_pref(&parser.parse_string()?);
            }
            "theme" => {
                settings.theme = HostTheme::from_pref(&parser.parse_string()?);
            }
            "module_theme" => {
                settings.module_theme = ModuleThemePref::from_pref(&parser.parse_string()?);
            }
            "ui_font" => {
                settings.ui_font = HostUiFont::from_pref(&parser.parse_string()?);
            }
            "ui_scale" => {
                settings.ui_scale = HostUiScale::from_pref(&parser.parse_string()?);
            }
            "restore_session" => {
                settings.restore_session = parser.parse_bool()?;
            }
            "home_start" => {
                settings.home_start = HomeStart::from_pref(&parser.parse_string()?);
            }
            "home_view" => {
                settings.home_view = HomeViewPref::from_pref(&parser.parse_string()?);
            }
            "show_file_path" => {
                settings.show_file_path = parser.parse_bool()?;
            }
            "mcp_op_log" => {
                settings.mcp_op_log = parser.parse_bool()?;
            }
            _ => parser.skip_value()?,
        }
        Some(())
    })?;
    Some(settings)
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b' ' | b'\n' | b'\r' | b'\t') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    fn next_byte(&mut self) -> Option<u8> {
        let b = self.bytes.get(self.pos).copied()?;
        self.pos += 1;
        Some(b)
    }

    fn expect_byte(&mut self, expected: u8) -> Option<()> {
        self.skip_ws();
        if self.bytes.get(self.pos).copied() == Some(expected) {
            self.pos += 1;
            Some(())
        } else {
            None
        }
    }

    fn parse_object(
        &mut self,
        mut on_field: impl FnMut(String, &mut Self) -> Option<()>,
    ) -> Option<()> {
        self.expect_byte(b'{')?;
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Some(());
        }
        loop {
            let key = self.parse_string()?;
            self.expect_byte(b':')?;
            on_field(key, self)?;
            match self.peek()? {
                b',' => self.pos += 1,
                b'}' => {
                    self.pos += 1;
                    return Some(());
                }
                _ => return None,
            }
        }
    }

    fn parse_string_array(&mut self) -> Option<Vec<String>> {
        self.expect_byte(b'[')?;
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Some(items);
        }
        loop {
            items.push(self.parse_string()?);
            match self.peek()? {
                b',' => self.pos += 1,
                b']' => {
                    self.pos += 1;
                    return Some(items);
                }
                _ => return None,
            }
        }
    }

    fn parse_bool(&mut self) -> Option<bool> {
        self.skip_ws();
        if self.bytes.get(self.pos..self.pos + 4) == Some(b"true") {
            self.pos += 4;
            Some(true)
        } else if self.bytes.get(self.pos..self.pos + 5) == Some(b"false") {
            self.pos += 5;
            Some(false)
        } else {
            None
        }
    }

    fn parse_usize(&mut self) -> Option<usize> {
        self.skip_ws();
        let start = self.pos;
        while let Some(&b) = self.bytes.get(self.pos) {
            if b.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return None;
        }
        let s = std::str::from_utf8(self.bytes.get(start..self.pos)?).ok()?;
        s.parse::<usize>().ok()
    }

    fn parse_string(&mut self) -> Option<String> {
        self.expect_byte(b'"')?;
        let mut out = String::new();
        while let Some(b) = self.next_byte() {
            match b {
                b'"' => return Some(out),
                b'\\' => {
                    let esc = self.next_byte()?;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{08}'),
                        b'f' => out.push('\u{0C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.parse_hex4()?;
                            if (0xD800..=0xDBFF).contains(&code) {
                                // Surrogate pair
                                if self.next_byte() != Some(b'\\') || self.next_byte() != Some(b'u')
                                {
                                    return None;
                                }
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return None;
                                }
                                let combined = 0x10000
                                    + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                                out.push(char::from_u32(combined)?);
                            } else {
                                out.push(char::from_u32(code as u32)?);
                            }
                        }
                        _ => return None,
                    }
                }
                _ if b < 0x20 => return None,
                first if first < 0x80 => out.push(first as char),
                first => {
                    // Đọc đủ UTF-8 sequence từ slice gốc.
                    let start = self.pos - 1;
                    let width = if first & 0xE0 == 0xC0 {
                        2
                    } else if first & 0xF0 == 0xE0 {
                        3
                    } else if first & 0xF8 == 0xF0 {
                        4
                    } else {
                        return None;
                    };
                    let end = start + width;
                    let slice = self.bytes.get(start..end)?;
                    let s = std::str::from_utf8(slice).ok()?;
                    out.push_str(s);
                    self.pos = end;
                }
            }
        }
        None
    }

    fn parse_hex4(&mut self) -> Option<u16> {
        let slice = self.bytes.get(self.pos..self.pos + 4)?;
        let s = std::str::from_utf8(slice).ok()?;
        let val = u16::from_str_radix(s, 16).ok()?;
        self.pos += 4;
        Some(val)
    }

    fn skip_value(&mut self) -> Option<()> {
        match self.peek()? {
            b'"' => {
                let _ = self.parse_string()?;
                Some(())
            }
            b'{' => self.parse_object(|_, p| p.skip_value()),
            b'[' => {
                self.expect_byte(b'[')?;
                if self.peek() == Some(b']') {
                    self.pos += 1;
                    return Some(());
                }
                loop {
                    self.skip_value()?;
                    match self.peek()? {
                        b',' => self.pos += 1,
                        b']' => {
                            self.pos += 1;
                            return Some(());
                        }
                        _ => return None,
                    }
                }
            }
            b't' => {
                if self.bytes.get(self.pos..self.pos + 4) == Some(b"true") {
                    self.pos += 4;
                    Some(())
                } else {
                    None
                }
            }
            b'f' => {
                if self.bytes.get(self.pos..self.pos + 5) == Some(b"false") {
                    self.pos += 5;
                    Some(())
                } else {
                    None
                }
            }
            b'n' => {
                if self.bytes.get(self.pos..self.pos + 4) == Some(b"null") {
                    self.pos += 4;
                    Some(())
                } else {
                    None
                }
            }
            b'-' | b'0'..=b'9' => {
                while let Some(&b) = self.bytes.get(self.pos) {
                    if matches!(b, b'-' | b'+' | b'.' | b'e' | b'E' | b'0'..=b'9') {
                        self.pos += 1;
                    } else {
                        break;
                    }
                }
                Some(())
            }
            _ => None,
        }
    }
}

fn write_text_atomic(target: &Path, text: &str) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Không tạo được thư mục {}: {e}", parent.display()))?;
    }
    let file_name = target
        .file_name()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or("state.json");
    let tmp = target.with_file_name(format!("{file_name}.{}.tmp", std::process::id()));
    std::fs::write(&tmp, text.as_bytes())
        .map_err(|e| format!("Không ghi được tệp {}: {e}", tmp.display()))?;
    if let Err(rename_err) = std::fs::rename(&tmp, target) {
        let _ = std::fs::remove_file(&tmp);
        std::fs::write(target, text.as_bytes()).map_err(|write_err| {
            format!(
                "Không lưu được tệp {} ({rename_err}; {write_err})",
                target.display()
            )
        })?;
    }
    Ok(())
}
