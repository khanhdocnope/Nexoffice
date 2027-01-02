//! Cấu hình AI: địa chỉ và model nằm trong `ai.json`; khóa API nằm trong
//! Windows Credential Manager, không ghi ra tệp.

use std::path::Path;

use serde_json::{Value, json};

#[cfg(windows)]
fn entry(base_url: &str) -> Option<keyring::Entry> {
    // Khóa gắn với địa chỉ API: đổi địa chỉ không gửi khóa cũ sang máy chủ khác.
    keyring::Entry::new("NexOffice AI", base_url.trim().trim_end_matches('/')).ok()
}

pub(crate) fn load_key(base_url: &str) -> String {
    let saved = load_saved_key(base_url);
    if saved.is_empty() {
        env_key(base_url).unwrap_or_default()
    } else {
        saved
    }
}

fn load_saved_key(base_url: &str) -> String {
    #[cfg(windows)]
    {
        entry(base_url)
            .and_then(|e| e.get_password().ok())
            .unwrap_or_default()
    }
    #[cfg(not(windows))]
    {
        let _ = base_url;
        String::new()
    }
}

/// Khóa rỗng nghĩa là xóa khóa đã lưu.
pub(crate) fn save_key(base_url: &str, key: &str) -> Result<(), String> {
    // Khóa từ biến môi trường không được chép vào Credential Manager.
    if env_key(base_url).as_deref() == Some(key) {
        return Ok(());
    }
    #[cfg(windows)]
    {
        let entry = entry(base_url).ok_or("Không mở được Credential Manager")?;
        if key.is_empty() {
            let _ = entry.delete_credential();
            Ok(())
        } else {
            entry.set_password(key).map_err(|e| e.to_string())
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (base_url, key);
        Ok(())
    }
}

pub(crate) const GOOGLE_URL: &str = "https://generativelanguage.googleapis.com/v1beta/openai";
pub(crate) const GOOGLE_MODEL: &str = "gemini-3.5-flash-lite";

/// `(tên, địa chỉ, model mặc định)`.
pub(crate) const PROVIDERS: [(&str, &str, &str); 4] = [
    ("Google Gemini", GOOGLE_URL, GOOGLE_MODEL),
    ("OpenAI", "https://api.openai.com/v1", ""),
    ("OpenRouter", "https://openrouter.ai/api/v1", ""),
    ("Ollama (local)", "http://localhost:11434/v1", ""),
];

/// Khóa Google lấy từ biến môi trường, chỉ dùng cho địa chỉ của Google.
fn env_key(base_url: &str) -> Option<String> {
    (base_url.trim().trim_end_matches('/') == GOOGLE_URL)
        .then(|| std::env::var("GEMINI_API_KEY").ok())
        .flatten()
        .filter(|k| !k.is_empty())
}

/// Trả về `(base_url, model)`; chưa cấu hình thì dùng Google.
pub(crate) fn load(dir: &Path) -> (String, String) {
    let value: Value = std::fs::read_to_string(dir.join("ai.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null);
    let field = |name: &str| value[name].as_str().unwrap_or_default().to_string();
    let (base_url, model) = (field("base_url"), field("model"));
    if base_url.is_empty() {
        (GOOGLE_URL.to_string(), GOOGLE_MODEL.to_string())
    } else {
        (base_url, model)
    }
}

pub(crate) fn save(dir: &Path, base_url: &str, model: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let value = json!({"base_url": base_url, "model": model});
    std::fs::write(dir.join("ai.json"), value.to_string())
}

/// Giới hạn token đầu ra: `(mã lưu, tên Việt, tên Anh, số token)`.
pub(crate) const OUTPUT_LEVELS: [(&str, &str, &str, u32); 4] = [
    ("low", "Thấp", "Low", 2_048),
    ("medium", "Vừa", "Medium", 8_192),
    ("high", "Cao", "High", 16_384),
    // 0: không gửi giới hạn, theo mức tối đa của nhà cung cấp.
    ("max", "Max", "Max", 0),
];

pub(crate) struct Prompts {
    /// Chỉ số trong `OUTPUT_LEVELS`.
    pub level: usize,
    pub instructions: String,
    /// `(tên, nội dung)`
    pub templates: Vec<(String, String)>,
    /// Người dùng đã cho phép áp dụng đề xuất sửa ngay khi AI đề xuất (mặc định tắt).
    pub auto_edit: bool,
}

impl Default for Prompts {
    fn default() -> Self {
        Self {
            level: 1,
            instructions: String::new(),
            templates: Vec::new(),
            auto_edit: false,
        }
    }
}

pub(crate) fn load_prompts(dir: &Path) -> Prompts {
    let value: Value = std::fs::read_to_string(dir.join("ai-prompts.json"))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or(Value::Null);
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    Prompts {
        level: OUTPUT_LEVELS
            .iter()
            .position(|l| value["output"] == l.0)
            .unwrap_or(1),
        instructions: text(&value["instructions"]),
        templates: value["templates"]
            .as_array()
            .map(|list| list.iter().map(|t| (text(&t[0]), text(&t[1]))).collect())
            .unwrap_or_default(),
        auto_edit: value["auto_edit"].as_bool().unwrap_or(false),
    }
}

pub(crate) fn save_prompts(dir: &Path, prompts: &Prompts) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let value = json!({
        "output": OUTPUT_LEVELS[prompts.level].0,
        "instructions": prompts.instructions,
        "templates": prompts.templates,
        "auto_edit": prompts.auto_edit,
    });
    std::fs::write(dir.join("ai-prompts.json"), value.to_string())
}
