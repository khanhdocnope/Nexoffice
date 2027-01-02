//! Smoke E2E: NexHostState opens a real file through registered adapters, saves it
//! and closes the tab.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use nexoffice_host::{ModuleKind, NexDocumentModule, NexHostState};
use nexoffice_mod_deck::{DeckConfig, DeckModule};
use nexoffice_mod_pdf::{PdfConfig, PdfModule};
use nexoffice_mod_sheet::{SheetModule, default_services};
use nexoffice_mod_word::{WordConfig, WordModule};

const WORD_DOCX_FIXTURE: &[u8] =
    include_bytes!("../../../upstream/word/crates/validate/corpus/calibration/00-control.docx");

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

fn test_ctx() -> egui::Context {
    let ctx = egui::Context::default();
    gridcraft_ui_egui::framework::install_headless(&ctx);
    gridcraft_ui_egui::SheetApp::setup_context(&ctx, false);
    let mut init_out = ctx.run_ui(egui::RawInput::default(), |_| {});
    init_out.textures_delta.clear();
    ctx
}

fn test_host(data_dir: PathBuf) -> NexHostState {
    let mut host = NexHostState::default();
    host.set_data_dir(Some(data_dir));
    host.register_opener(
        ModuleKind::Word,
        Box::new(|ctx, path, _recovery| {
            WordModule::open_with_config(ctx, path, WordConfig::default().without_persistence())
                .map(|m| Box::new(m) as Box<dyn NexDocumentModule>)
        }),
    );
    host.register_opener(
        ModuleKind::Sheet,
        Box::new(|_ctx, path, _recovery| {
            SheetModule::open(path, default_services())
                .map(|m| Box::new(m) as Box<dyn NexDocumentModule>)
        }),
    );
    host.register_opener(
        ModuleKind::Deck,
        Box::new(|ctx, path, _recovery| {
            DeckModule::open_with_config(ctx, path, &DeckConfig::default().without_persistence())
                .map(|m| Box::new(m) as Box<dyn NexDocumentModule>)
        }),
    );
    host.register_opener(
        ModuleKind::Pdf,
        Box::new(|ctx, path, _recovery| {
            PdfModule::open_with_config(ctx, path, &PdfConfig::default().without_persistence())
                .map(|m| Box::new(m) as Box<dyn NexDocumentModule>)
        }),
    );
    host
}

fn create_xlsx(path: &Path) -> Result<(), String> {
    let mut session = gridcraft_engine::Session::new();
    session
        .execute("file.new", serde_json::json!({}))
        .map_err(|e| e.to_string())?;
    session
        .execute(
            "cell.set",
            serde_json::json!({"cell": "A1", "input": "NexOffice"}),
        )
        .map_err(|e| e.to_string())?;
    session
        .execute(
            "file.save",
            serde_json::json!({"path": path.to_string_lossy()}),
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn create_pptx(path: &Path) -> Result<(), String> {
    let mut session = deckcraft_engine::Session::default();
    session
        .execute("file.new", &serde_json::json!({}))
        .map_err(|e| e.to_string())?;
    session
        .execute(
            "file.export",
            &serde_json::json!({"path": path.to_string_lossy(), "format": "pptx"}),
        )
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn create_pdf(path: &Path) -> Result<(), String> {
    let bytes = pdfcraft_engine::Session::new()
        .create_blank(595.0, 842.0, 1)
        .map_err(|e| e.to_string())?;
    std::fs::write(path, bytes.as_slice()).map_err(|e| e.to_string())
}

fn roundtrip(
    ctx: &egui::Context,
    host: &mut NexHostState,
    path: &Path,
    kind: ModuleKind,
    magic: &[u8],
) -> Result<(), String> {
    let id = host
        .open_path(ctx, path)
        .map_err(|e| format!("open {}: {e}", path.display()))?;
    assert_eq!(host.tab_count(), 1, "{}", path.display());
    let info = host
        .active_document_info()
        .ok_or_else(|| format!("missing active tab info for {}", path.display()))?;
    assert_eq!(info.kind, kind);
    assert_eq!(info.path.as_deref(), Some(path));
    assert!(!info.dirty);

    // Let async open paths (PDF) settle before saving.
    host.run_logic_all(ctx);
    std::thread::sleep(Duration::from_millis(20));
    host.run_logic_all(ctx);

    let mut saved = false;
    for _ in 0..100 {
        host.clear_notice();
        host.save_active(ctx);
        host.run_logic_all(ctx);
        let info = host.active_document_info();
        let pending = host
            .active_tab()
            .is_some_and(|tab| tab.module.save_pending());
        if host.last_notice().is_none() && !pending && info.as_ref().is_some_and(|info| !info.dirty)
        {
            saved = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        saved,
        "save failed for {}: {:?}",
        path.display(),
        host.last_notice()
    );

    let bytes =
        std::fs::read(path).map_err(|e| format!("read {} after save: {e}", path.display()))?;
    assert!(
        bytes.starts_with(magic),
        "{} is not a valid document after save",
        path.display()
    );
    assert!(
        !host
            .active_document_info()
            .ok_or("missing active tab info after save")?
            .dirty
    );

    assert!(
        host.request_close_tab(id),
        "saved tab should close without prompt"
    );
    assert_eq!(host.tab_count(), 0);
    assert!(host.active_tab().is_none());
    Ok(())
}

#[test]
fn host_adapter_smoke_open_save_close() -> Result<(), String> {
    #[allow(unsafe_code)]
    unsafe {
        // SAFETY: only one test runs in this integration-test binary, before SheetModule loads.
        std::env::set_var("NEXOFFICE_NO_PREFS", "1");
    }
    let dir = TestDir::new("nexoffice-host-adapter-smoke")?;
    let ctx = test_ctx();
    let mut host = test_host(dir.path().join("data"));

    let word_path = dir.path().join("report.docx");
    std::fs::write(&word_path, WORD_DOCX_FIXTURE).map_err(|e| e.to_string())?;
    roundtrip(&ctx, &mut host, &word_path, ModuleKind::Word, b"PK")?;

    let sheet_path = dir.path().join("budget.xlsx");
    create_xlsx(&sheet_path)?;
    roundtrip(&ctx, &mut host, &sheet_path, ModuleKind::Sheet, b"PK")?;

    let deck_path = dir.path().join("slides.pptx");
    create_pptx(&deck_path)?;
    roundtrip(&ctx, &mut host, &deck_path, ModuleKind::Deck, b"PK")?;

    let pdf_path = dir.path().join("document.pdf");
    create_pdf(&pdf_path)?;
    roundtrip(&ctx, &mut host, &pdf_path, ModuleKind::Pdf, b"%PDF")?;
    Ok(())
}
