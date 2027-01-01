use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::mpsc::channel;

use serde_json::json;

use super::client::{self, Endpoint, Event, completions_url};
use crate::NexHostState;

#[test]
fn only_https_or_localhost() {
    assert!(completions_url("https://api.example.com/v1/").is_ok());
    assert!(completions_url("http://localhost:11434/v1").is_ok());
    assert!(completions_url("http://127.0.0.1/v1").is_ok());
    assert!(completions_url("http://example.com/v1").is_err());
    assert!(completions_url("http://localhost:1@example.com/v1").is_err());
    assert!(completions_url("http://localhost.example.com/v1").is_err());
}

#[test]
fn closed_or_unlisted_documents_are_refused() {
    let host = NexHostState::default();
    let answer = host.run_ai_tool("read", &json!({"doc": 7}));
    assert!(answer.contains("không được phép"));
}

/// Máy chủ giả: lượt 1 gọi công cụ, lượt 2 trả lời.
#[test]
fn tool_round_trip_against_local_server() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = std::thread::spawn(move || {
        let replies = [
            json!({"choices": [{"message": {"role": "assistant", "content": null, "tool_calls": [
                {"id": "c1", "type": "function",
                 "function": {"name": "search", "arguments": "{\"query\":\"x\"}"}}]}}]}),
            json!({"choices": [{"message": {"role": "assistant", "content": "xong"}}]}),
        ];
        let mut bodies = Vec::new();
        for reply in replies {
            let (mut socket, _) = listener.accept().unwrap();
            let mut data = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = socket.read(&mut buf).unwrap();
                data.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&data).to_lowercase();
                if let Some(end) = text.find("\r\n\r\n") {
                    let length: usize = text
                        .lines()
                        .find_map(|l| l.strip_prefix("content-length:"))
                        .map_or(0, |v| v.trim().parse().unwrap());
                    if data.len() >= end + 4 + length {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            bodies.push(String::from_utf8_lossy(&data).into_owned());
            let body = reply.to_string();
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
        bodies
    });
    let (events, receiver) = channel();
    let endpoint = Endpoint {
        base_url: format!("http://127.0.0.1:{port}/v1"),
        model: "m".into(),
        api_key: "k".into(),
        max_tokens: 2_048,
    };
    client::run(
        endpoint,
        vec![json!({"role": "user", "content": "hi"})],
        events,
        || {},
    );
    let mut answer = None;
    for event in receiver {
        match event {
            Event::Tool { name, reply, .. } => {
                assert_eq!(name, "search");
                reply.send("P3: kết quả".into()).unwrap();
            }
            Event::Done(result) => answer = Some(result),
        }
    }
    assert_eq!(answer, Some(Ok("xong".to_string())));
    let bodies = server.join().unwrap();
    assert!(bodies[1].contains("P3: kết quả"));
}

#[test]
fn history_drops_oldest_turns() {
    let long = "a".repeat(super::HISTORY_CHARS);
    let chat = vec![(true, long), (false, "b".into()), (true, "c".into())];
    assert_eq!(super::history_start(&chat), 2);
    assert_eq!(super::history_start(&chat[1..]), 1);
}
