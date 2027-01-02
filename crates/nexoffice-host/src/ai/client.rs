//! Vòng hội thoại với API tương thích OpenAI, chạy trên luồng nền.
//! Luồng này không chạm tài liệu: mọi công cụ được gửi về luồng giao diện để thực thi.

use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use serde_json::{Value, json};

const MAX_ROUNDS: usize = 40;

#[derive(Clone)]
pub(crate) struct Endpoint {
    pub base_url: String,
    pub model: String,
    pub api_key: String,
    pub max_tokens: u32,
}

pub(crate) enum Event {
    Tool {
        name: String,
        args: Value,
        reply: Sender<String>,
    },
    Done(Result<String, String>),
}

/// HTTPS bắt buộc, trừ máy chủ chạy ngay trên máy này (ví dụ Ollama).
pub(crate) fn completions_url(base: &str) -> Result<String, String> {
    let base = base.trim().trim_end_matches('/');
    let local = base.strip_prefix("http://").is_some_and(|rest| {
        let authority = rest.split('/').next().unwrap_or_default();
        let host = authority.rsplit_once(':').map_or(authority, |(h, _)| h);
        !authority.contains('@') && (host == "localhost" || host == "127.0.0.1")
    });
    if base.starts_with("https://") || local {
        Ok(format!("{base}/chat/completions"))
    } else {
        Err("Địa chỉ API phải dùng https:// (http:// chỉ cho localhost)".to_string())
    }
}

fn tool(name: &str, description: &str, properties: Value, required: &[&str]) -> Value {
    json!({"type": "function", "function": {
        "name": name,
        "description": description,
        "parameters": {"type": "object", "properties": properties, "required": required},
    }})
}

fn tools() -> Value {
    let doc = json!({
        "type": "integer",
        "description": "Document id from list_documents; omit for the current tab"
    });
    json!([
        tool(
            "list_documents",
            "List the open documents you are allowed to read, with their ids",
            json!({}),
            &[]
        ),
        tool(
            "outline",
            "Get the headings and structure of a document",
            json!({"doc": doc}),
            &[]
        ),
        tool(
            "search",
            "Find a keyword or phrase in a document",
            json!({"doc": doc, "query": {"type": "string"}}),
            &["query"]
        ),
        tool(
            "read",
            "Read one chunk of document text starting at character offset (default 0)",
            json!({"doc": doc, "offset": {"type": "integer"}}),
            &[]
        ),
        tool(
            "propose_edit",
            "Suggest replacing text in a Word document; the user approves before it changes. \
             find must be copied exactly, stay within one paragraph and occur only once",
            json!({"doc": doc, "find": {"type": "string"}, "replace": {"type": "string"}}),
            &["find", "replace"]
        ),
        tool(
            "propose_insert",
            "Suggest inserting text into a Word document; the user approves before it is inserted. \
             anchor must be copied exactly, stay within one paragraph and occur only once. \
             For a new paragraph, start text with \\n when inserting after the end of a paragraph, \
             or end it with \\n when inserting before its start",
            json!({
                "doc": doc,
                "anchor": {"type": "string"},
                "position": {"type": "string", "enum": ["before", "after"]},
                "text": {"type": "string"}
            }),
            &["anchor", "position", "text"]
        ),
    ])
}

fn post(agent: &ureq::Agent, url: &str, key: &str, body: &Value) -> Result<Value, String> {
    let mut request = agent.post(url).header("Content-Type", "application/json");
    if !key.is_empty() {
        request = request.header("Authorization", format!("Bearer {key}"));
    }
    let mut response = request
        .send(body.to_string().as_str())
        .map_err(|e| format!("Không gọi được API: {e}"))?;
    let status = response.status();
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Không đọc được phản hồi: {e}"))?;
    if !status.is_success() {
        let short: String = text.chars().take(400).collect();
        return Err(format!("API trả về {status}: {short}"));
    }
    serde_json::from_str(&text).map_err(|e| format!("Phản hồi không phải JSON: {e}"))
}

/// Chạy đến khi model trả lời bằng văn bản. `None` khi giao diện đã hủy yêu cầu.
fn converse(
    endpoint: &Endpoint,
    mut messages: Vec<Value>,
    events: &Sender<Event>,
    wake: &dyn Fn(),
) -> Option<Result<String, String>> {
    let url = match completions_url(&endpoint.base_url) {
        Ok(url) => url,
        Err(e) => return Some(Err(e)),
    };
    // Không theo chuyển hướng: nội dung tài liệu chỉ đi tới đúng địa chỉ người dùng nhập.
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(180)))
        .http_status_as_error(false)
        .max_redirects(0)
        .build()
        .into();
    for _ in 0..MAX_ROUNDS {
        let mut body = json!({"model": endpoint.model, "messages": messages, "tools": tools()});
        // OpenAI đã đổi tên tham số; các máy chủ tương thích vẫn dùng max_tokens.
        let limit = if url.starts_with("https://api.openai.com/") {
            "max_completion_tokens"
        } else {
            "max_tokens"
        };
        if endpoint.max_tokens > 0 {
            body[limit] = json!(endpoint.max_tokens);
        }
        let value = match post(&agent, &url, &endpoint.api_key, &body) {
            Ok(value) => value,
            Err(e) => return Some(Err(e)),
        };
        let message = value["choices"][0]["message"].clone();
        let truncated = value["choices"][0]["finish_reason"] == "length";
        let calls = message["tool_calls"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        const CUT: &str = "Câu trả lời chạm giới hạn token, hãy chọn mức cao hơn trong Cài đặt";
        // Lệnh gọi công cụ bị cắt giữa chừng thì không thực thi.
        if truncated && !calls.is_empty() {
            return Some(Err(CUT.to_string()));
        }
        if calls.is_empty() {
            return Some(match message["content"].as_str() {
                Some(text) if truncated => Ok(format!("{text}\n\n[{CUT}]")),
                Some(text) => Ok(text.to_string()),
                None => Err("API không trả về nội dung".to_string()),
            });
        }
        messages.push(message);
        for call in calls {
            let name = call["function"]["name"].as_str().unwrap_or_default();
            let args = call["function"]["arguments"]
                .as_str()
                .and_then(|a| serde_json::from_str(a).ok())
                .unwrap_or(Value::Null);
            let (reply, answer) = channel();
            events
                .send(Event::Tool {
                    name: name.to_string(),
                    args,
                    reply,
                })
                .ok()?;
            wake();
            let content = answer.recv().ok()?;
            messages.push(json!({"role": "tool", "tool_call_id": call["id"], "content": content}));
        }
    }
    Some(Err("AI gọi công cụ quá nhiều lần".to_string()))
}

/// Danh sách model từ `GET {base}/models`, theo chuẩn OpenAI.
pub(crate) fn list_models(base: &str, key: &str) -> Result<Vec<String>, String> {
    let url = completions_url(base)?.replace("/chat/completions", "/models");
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        .max_redirects(0)
        .build()
        .into();
    let mut request = agent.get(&url);
    if !key.is_empty() {
        request = request.header("Authorization", &format!("Bearer {key}"));
    }
    let mut response = request
        .call()
        .map_err(|e| format!("Không gọi được API: {e}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("API trả về {status}"));
    }
    let text = response
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Không đọc được phản hồi: {e}"))?;
    let value: Value =
        serde_json::from_str(&text).map_err(|e| format!("Phản hồi không phải JSON: {e}"))?;
    let mut models: Vec<String> = value["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m["id"].as_str())
        .map(|id| id.strip_prefix("models/").unwrap_or(id).to_string())
        .collect();
    models.sort();
    Ok(models)
}

pub(crate) fn run(
    endpoint: Endpoint,
    messages: Vec<Value>,
    events: Sender<Event>,
    wake: impl Fn() + Send + 'static,
) {
    std::thread::spawn(move || {
        if let Some(result) = converse(&endpoint, messages, &events, &wake) {
            let _ = events.send(Event::Done(result));
            wake();
        }
    });
}
