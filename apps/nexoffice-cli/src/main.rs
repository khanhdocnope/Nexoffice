//! nexoffice-cli — Cổng MCP hợp nhất (P6).
//! Bắt buộc --automation-read-root và --automation-write-root (Luật 18).

use std::path::PathBuf;
use std::process::ExitCode;

fn parse_flag(args: &[String], flag: &str) -> Option<PathBuf> {
    let pos = args.iter().position(|a| a == flag)?;
    args.get(pos + 1).map(PathBuf::from)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "mcp") {
        let read_root = parse_flag(&args, "--automation-read-root");
        let write_root = parse_flag(&args, "--automation-write-root");
        if read_root.is_none() || write_root.is_none() {
            eprintln!(
                "Lỗi (Luật 18): lệnh `mcp` bắt buộc phải có --automation-read-root và --automation-write-root."
            );
            return ExitCode::from(2);
        }
        println!("nexoffice-cli mcp: sẵn sàng phục vụ stdio JSON-RPC (bộ khung P6).");
        return ExitCode::SUCCESS;
    }
    println!(
        "Sử dụng: nexoffice-cli mcp --automation-read-root <DIR> --automation-write-root <DIR>"
    );
    ExitCode::SUCCESS
}
