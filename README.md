<div align="center">

<img src="assets/app-icon/hicolor/256x256/apps/nexoffice.png" alt="NexOffice Logo" width="112" />

# NexOffice

**A unified, offline-first Rust office suite — Word, Excel, PowerPoint, and PDF in a single Windows window.**

[![Rust](https://img.shields.io/badge/Rust-1.95%20(Edition%202024)-orange?logo=rust)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/License-MIT%20%2F%20Apache--2.0-blue)](LICENSE-MIT)
[![Platform](https://img.shields.io/badge/Platform-Windows%20x64-0078D6?logo=windows)](https://github.com/khanhdocnope/Nexoffice/releases)
[![Release](https://img.shields.io/badge/Release-v0.2.0-0F766E)](https://github.com/khanhdocnope/Nexoffice/releases/tag/v0.2.0)

**English** | [Tiếng Việt](README.vi.md)

</div>

---

## Overview

**NexOffice** (`NexOffice.exe`) combines four open-source Rust document engines and UI frontends (derived from MIT / Apache-2.0 upstream projects) into a single native desktop process using `egui` / `eframe`, unified by a custom multi-tab host shell (`nexoffice-host`) and a two-column **Home Hub**.

| Module | Document Types | Supported Formats | Workspace Path | Adapter Crate |
| :--- | :--- | :--- | :--- | :--- |
| **Word** | Documents | `.docx`, `.doc`, `.rtf`, `.md`, `.odt` | [`upstream/word`](upstream/word) | [`nexoffice-mod-word`](crates/nexoffice-mod-word) |
| **Excel** | Spreadsheets | `.xlsx`, `.xlsm`, `.xls`, `.ods`, `.csv` | [`upstream/excel`](upstream/excel) | [`nexoffice-mod-sheet`](crates/nexoffice-mod-sheet) |
| **PowerPoint** | Presentations | `.pptx`, `.ppt`, `.odp` | [`upstream/powerpoint`](upstream/powerpoint) | [`nexoffice-mod-deck`](crates/nexoffice-mod-deck) |
| **PDF** | PDF View & Edit | `.pdf` | [`upstream/pdf`](upstream/pdf) | [`nexoffice-mod-pdf`](crates/nexoffice-mod-pdf) |

---

## Preview

### Home Hub
Two-column workspace launcher defaulting to **Recent**, featuring the NexOffice brand header, pinned folders (hover to unpin with `×`), 4 quick-create document cards with vector icons (`W`, `X`, `P`, `PDF`), background real page-1 / slide-1 previews for **Word, Excel, PowerPoint, and PDF**, real-time search, format filter pills, single-item `×` / multi-select **Select** / **Clear all** history actions, and Grid / List modes.

![NexOffice Home Hub](docs/images/home-hub-en.png)
![NexOffice Home Hub List Dark](docs/images/home-list-dark-en.png)

### Floating Settings Modal (Light & Dark)
Centered overlay settings (`Ctrl+,`) with searchable left navigation, **System / Light / Dark** themes, inner module theme sync (**Sync / Light / Dark / Independent**), UI font & scale picker, Home Hub defaults (including **Show file path** on hover, off by default), Windows Explorer **Open with** registration (`HKCU`), PDF OCR model management, an **Agent operation log (MCP)** toggle, and a dedicated **AI assistant** tab for provider settings.

![NexOffice Settings Light](docs/images/settings-light-en.png)
![NexOffice Settings Dark](docs/images/settings-dark-en.png)

### AI Assistant Settings
Provider, base URL, API key (stored in the OS keyring), model selection with live listing from the provider, answer-length presets, and custom instructions. Document content is sent to the chosen provider only when you ask the AI. The **OCR & Tools** tab also hosts the agent operation log toggle.

![NexOffice AI Assistant Settings](docs/images/settings-ai-en.png)
![NexOffice OCR Tools and MCP Log](docs/images/settings-tools-en.png)

---

## Key Features

- **Unified Single-Window Tab Shell:** Open Word, Excel, PowerPoint, and PDF files side by side with isolated `egui::Id` scopes, unsaved-change prompts on close/quit, and session persistence (`session.json`, `recent_files.json`, `folders.txt`).
- **Single-Instance IPC (Windows):** Launching a second file from Explorer or CLI hands the path over to the existing `NexOffice.exe` window via Named Pipe and brings it to focus.
- **Bilingual UI & Vietnamese Typography:** Instant **Auto / VI / EN** switching, **Inter** (`OFL-1.1`) embedded across all UI font families (`Proportional`, `Monospace`, `ui`, `ui-bold`) with optional system fonts (`Segoe UI`, `Arial`, `Tahoma`), text scaling, and full IME / Telex input forwarding.
- **Floating Settings & Windows Integration:** Searchable overlay modal (`Ctrl+,`) with **System / Light / Dark** themes, session restore toggle, and one-click **Open with › NexOffice** File Explorer integration (`HKCU`, no Admin needed).
- **Real Document Thumbnails & NSIS Installer:** Background worker renders page-1 / slide-1 previews for **Word, Excel, PowerPoint, and PDF** on Home Hub; CI ships a bilingual per-user Windows installer (`NexOffice-Setup-windows-x64.exe`).
- **Offline-First:** Zero telemetry, auto-updaters, or background network calls. Optional PDF OCR models are installed strictly on user action (from a local directory or explicit online download); AI features contact the configured provider only when you explicitly ask the assistant.
- **One-Touch PDF Export:** From the command palette (`Ctrl+K`), export the open Word, Excel, or PowerPoint document to a PDF placed next to its source file in a single action.
- **MCP / Automation CLI (`nexoffice-cli`):** Unified JSON-RPC / MCP tool host exposing `word.*`, `sheet.*`, `deck.*`, `pdf.*`, and `host.*` commands within configured read/write roots — including GUI-side tools to inspect, read, outline, and search the document open in the running window, with every agent operation recorded in a local JSONL log you can turn off in Settings.

---

## Workspace Architecture

```text
nexoffice/
├── apps/
│   ├── nexoffice/           # Unified Windows desktop binary (eframe + wgpu/glow fallback)
│   └── nexoffice-cli/       # Unified MCP / JSON-RPC automation server
├── crates/
│   ├── nexoffice-host/      # Host shell, Home Hub, color-coded tab strip, session & settings
│   ├── nexoffice-mod-word/  # Word module adapter
│   ├── nexoffice-mod-sheet/ # Excel module adapter
│   ├── nexoffice-mod-deck/  # PowerPoint module adapter
│   └── nexoffice-mod-pdf/   # PDF module adapter + explicit OCR model installer
├── upstream/
│   ├── word/                # Word engine & UI crates
│   ├── excel/               # Spreadsheet engine & UI crates
│   ├── powerpoint/          # Presentation engine & UI crates
│   └── pdf/                 # PDF engine, OCR & UI crates
├── patches/                 # Documented NexOffice adaptations (001–020)
├── packaging/windows/       # Bilingual per-user NSIS installer (nexoffice.nsi)
└── assets/app-icon/         # NexOffice PNG icon set & multi-size Windows .ico
```

---

## Getting Started

### Download Prebuilt Binary / Installer
Download the latest Windows x64 installer (`NexOffice-Setup-windows-x64.exe`) or portable zip (`NexOffice-windows-x64.zip`) from [GitHub Releases](https://github.com/khanhdocnope/Nexoffice/releases).

### Build from Source (Windows MSVC)

**Prerequisites:** Rust `1.95` (configured via [`rust-toolchain.toml`](rust-toolchain.toml)) and Visual Studio Build Tools (MSVC).

```powershell
# Run the unified desktop app
cargo run -p nexoffice --locked

# Build release executable
cargo build --release --locked -p nexoffice
# Output: target\release\nexoffice.exe

# Run lightweight host unit tests
cargo test -p nexoffice-host --lib --locked

# Launch lightweight UI shell preview (no heavy engine compilation)
cargo run -p nexoffice-host --example outer_ui_preview --locked
```

---

## License & Attributions

NexOffice is dual-licensed under the **MIT License** ([`LICENSE-MIT`](LICENSE-MIT)) or the **Apache License, Version 2.0** ([`LICENSE-APACHE`](LICENSE-APACHE)), at your option.

Upstream module notices, third-party dependencies, and bundled font licenses (including **Inter** under SIL OFL 1.1) are documented in [`NOTICE`](NOTICE) and each upstream module's `NOTICE` / `ATTRIBUTION.*` files.
