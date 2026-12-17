//! Giao diện dòng lệnh / máy chủ MCP hợp nhất cho NexOffice (G6).
//! Mở 0 cổng mạng; giao tiếp qua stdio JSON-RPC 2.0 và kênh pipe cục bộ tới `NexOffice.exe`.
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]

mod mcp;
mod pipe;

use std::io::{BufReader, BufWriter};

fn print_usage() {
    println!(
        "nexoffice-cli {} — NexOffice automation & MCP\n\
         Cách dùng:\n\
         \tnexoffice-cli mcp --automation-read-root <DIR> --automation-write-root <DIR> [--pipe <NAME>]",
        env!("CARGO_PKG_VERSION")
    );
}

fn run(args: Vec<String>) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("mcp") => {
            let config = mcp::parse_mcp_args(args.iter().skip(1))?;
            let mut server = mcp::UnifiedMcpServer::new(config)?;
            let stdin = std::io::stdin();
            let stdout = std::io::stdout();
            server
                .serve(BufReader::new(stdin.lock()), BufWriter::new(stdout.lock()))
                .map_err(|e| format!("Lỗi I/O MCP stdio: {e}"))
        }
        Some("-h" | "--help" | "help") | None => {
            print_usage();
            Ok(())
        }
        Some(cmd) => Err(format!(
            "Lệnh không được hỗ trợ `{cmd}` (dùng `nexoffice-cli mcp --automation-read-root <DIR> --automation-write-root <DIR>`)"
        )),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(err) = run(args) {
        let _ = std::io::Write::write_fmt(
            &mut std::io::stderr(),
            format_args!("nexoffice-cli: {err}\n"),
        );
        std::process::exit(1);
    }
}
