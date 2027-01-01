use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::*;

struct DummyMod {
    kind: ModuleKind,
    title: String,
    dirty: bool,
    path: Option<PathBuf>,
    save_ok: bool,
    save_as_pending: bool,
    pending_flag: Rc<Cell<bool>>,
    needs_bg_logic: bool,
    accepts_drops: bool,
    logic_calls: Rc<Cell<usize>>,
    received_drops: Rc<Cell<usize>>,
    parent_updates: Rc<Cell<usize>>,
}

impl DummyMod {
    fn boxed(dirty: bool, path: Option<&str>) -> Box<dyn NexDocumentModule> {
        Box::new(Self::raw(ModuleKind::Word, "Dummy", dirty, path))
    }

    fn raw(kind: ModuleKind, title: &str, dirty: bool, path: Option<&str>) -> Self {
        Self {
            kind,
            title: title.to_string(),
            dirty,
            path: path.map(PathBuf::from),
            save_ok: true,
            save_as_pending: false,
            pending_flag: Rc::new(Cell::new(false)),
            needs_bg_logic: true,
            accepts_drops: false,
            logic_calls: Rc::new(Cell::new(0)),
            received_drops: Rc::new(Cell::new(0)),
            parent_updates: Rc::new(Cell::new(0)),
        }
    }
}

impl NexDocumentModule for DummyMod {
    fn kind(&self) -> ModuleKind {
        self.kind
    }
    fn title(&self) -> &str {
        &self.title
    }
    fn is_dirty(&self) -> bool {
        self.dirty
    }
    fn file_path(&self) -> Option<&Path> {
        self.path.as_deref()
    }
    fn logic(&mut self, _ctx: &egui::Context) {
        self.logic_calls.set(self.logic_calls.get() + 1);
        if self.save_as_pending && !self.pending_flag.get() && self.path.is_none() {
            // Giả lập hộp thoại Save As đã xong trong nền.
            self.path = Some(PathBuf::from("saved_as.docx"));
            self.dirty = false;
        }
    }
    fn ui(&mut self, _ui: &mut egui::Ui) {}
    fn save(&mut self, _ctx: &egui::Context) -> SaveOutcome {
        if self.save_ok {
            self.dirty = false;
            SaveOutcome::Saved
        } else {
            SaveOutcome::Failed("lỗi".into())
        }
    }
    fn save_as(&mut self, _ctx: &egui::Context) -> SaveOutcome {
        if self.save_as_pending {
            self.pending_flag.set(true);
            SaveOutcome::Pending
        } else if self.save_ok {
            self.path = Some(PathBuf::from("saved_as.xlsx"));
            self.dirty = false;
            SaveOutcome::Saved
        } else {
            SaveOutcome::Failed("lỗi save_as".into())
        }
    }
    fn save_pending(&self) -> bool {
        self.pending_flag.get()
    }
    fn needs_background_logic(&self) -> bool {
        self.needs_bg_logic
    }
    fn accepts_dropped_files(&self) -> bool {
        self.accepts_drops
    }
    fn set_parent_frame(&mut self, _frame: Option<&eframe::Frame>) {
        self.parent_updates.set(self.parent_updates.get() + 1);
    }
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
        self.received_drops
            .set(self.received_drops.get() + raw.dropped_files.len());
    }
}

struct MinimalDefaultMod;

impl NexDocumentModule for MinimalDefaultMod {
    fn kind(&self) -> ModuleKind {
        ModuleKind::Sheet
    }
    fn title(&self) -> &str {
        "Minimal"
    }
    fn is_dirty(&self) -> bool {
        false
    }
    fn file_path(&self) -> Option<&Path> {
        None
    }
    fn logic(&mut self, _ctx: &egui::Context) {}
    fn ui(&mut self, _ui: &mut egui::Ui) {}
}

fn temp_test_dir(tag: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("nexoffice-host-test-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn extended_settings_roundtrip_and_legacy_compat() {
    let legacy = persistence::parse_settings_json(r#"{"language":"vi"}"#);
    assert_eq!(
        legacy,
        Some(HostSettings {
            language: HostLanguage::Vi,
            ..HostSettings::default()
        })
    );
    let custom = HostSettings {
        language: HostLanguage::En,
        theme: HostTheme::Dark,
        module_theme: ModuleThemePref::Light,
        ui_font: HostUiFont::SegoeUi,
        ui_scale: HostUiScale::Large,
        restore_session: false,
        home_start: HomeStart::FirstFolder,
        home_view: HomeViewPref::List,
        show_file_path: true,
        mcp_op_log: false,
    };
    let encoded = persistence::encode_settings_json(&custom);
    assert_eq!(persistence::parse_settings_json(&encoded), Some(custom));
    let mut default_host = NexHostState::default();
    assert_eq!(default_host.home.source, home_view::HomeSource::Recent);
    default_host.recent_files = vec![
        PathBuf::from("a.pdf"),
        PathBuf::from("b.docx"),
        PathBuf::from("c.xlsx"),
    ];
    default_host.remove_recent_paths(&[PathBuf::from("a.pdf"), PathBuf::from("c.xlsx")]);
    assert_eq!(default_host.recent_files(), &[PathBuf::from("b.docx")]);
}

#[test]
fn route_extensions_work() {
    assert_eq!(
        NexHostState::route_extension(Path::new("a.xlsx")),
        Some(ModuleKind::Sheet)
    );
    assert_eq!(
        NexHostState::route_extension(Path::new("b.pptx")),
        Some(ModuleKind::Deck)
    );
    assert_eq!(
        NexHostState::route_extension(Path::new("c.docx")),
        Some(ModuleKind::Word)
    );
    assert_eq!(
        NexHostState::route_extension(Path::new("d.pdf")),
        Some(ModuleKind::Pdf)
    );
    assert_eq!(NexHostState::route_extension(Path::new("e.exe")), None);
}

#[test]
fn dirty_tab_holds_close() {
    let mut host = NexHostState::default();
    let id = host.open_tab(DummyMod::boxed(true, None));
    assert!(!host.request_close_tab(id));
    assert_eq!(host.pending_close_id(), Some(id));
    assert_eq!(host.tab_count(), 1);
}

#[test]
fn close_prompt_sound_plays_once_per_prompt() {
    let mut host = NexHostState::default();
    let id = host.open_tab(DummyMod::boxed(true, None));
    assert!(host.should_play_close_prompt_sound(id));
    assert!(!host.should_play_close_prompt_sound(id));
    // Prompt đóng/cancel thì lần mở sau của cùng tab phát lại tiếng.
    host.close_prompt_sound_for = None;
    assert!(host.should_play_close_prompt_sound(id));
}

#[test]
fn clean_tab_closes_and_fixes_active_index() {
    let mut host = NexHostState::default();
    let a = host.open_tab(DummyMod::boxed(false, None));
    let _b = host.open_tab(DummyMod::boxed(false, None));
    assert!(host.request_close_tab(a));
    assert_eq!(host.tab_count(), 1);
    assert!(host.active_tab().is_some());
}

#[test]
fn force_close_clears_pending() {
    let mut host = NexHostState::default();
    let id = host.open_tab(DummyMod::boxed(true, None));
    assert!(!host.request_close_tab(id));
    host.force_close_tab(id);
    assert_eq!(host.tab_count(), 0);
    assert_eq!(host.pending_close_id(), None);
}

#[test]
fn quit_asks_dirty_tabs_one_by_one() {
    let mut host = NexHostState::default();
    let ctx = egui::Context::default();
    let a = host.open_tab(DummyMod::boxed(true, None));
    let b = host.open_tab(DummyMod::boxed(true, None));
    host.quit_pending = true;
    host.advance_quit(&ctx);
    assert_eq!(host.pending_close_id(), Some(a));
    host.save_then_close(a, &ctx);
    assert_eq!(host.pending_close_id(), Some(b));
    host.force_close_tab(b);
    host.advance_quit(&ctx);
    assert!(host.quit_allowed);
    assert_eq!(host.tab_count(), 0);
}

#[test]
fn open_path_errors_and_dedupes() {
    let mut host = NexHostState::default();
    let ctx = egui::Context::default();
    assert!(host.open_path(&ctx, Path::new("x.exe")).is_err());
    assert!(host.open_path(&ctx, Path::new("a.xlsx")).is_err());
    host.register_opener(
        ModuleKind::Sheet,
        Box::new(|_, p, _| Ok(DummyMod::boxed(false, p.to_str()))),
    );
    let first = host.open_path(&ctx, Path::new("a.xlsx"));
    let second = host.open_path(&ctx, Path::new("a.xlsx"));
    assert!(first.is_ok());
    assert_eq!(first.ok(), second.ok());
    assert_eq!(host.tab_count(), 1);
}

#[test]
fn open_path_or_notice_stores_error_in_notice_bar() {
    let mut host = NexHostState::default();
    let ctx = egui::Context::default();
    assert!(
        host.open_path_or_notice(&ctx, Path::new("missing.xyz"))
            .is_none()
    );
    let notice = host.last_notice().unwrap_or("");
    assert!(notice.contains("missing.xyz"));
    host.clear_notice();
    assert_eq!(host.last_notice(), None);
}

#[test]
fn blank_creation_works_for_registered_kinds() {
    let mut host = NexHostState::default();
    let ctx = egui::Context::default();
    assert!(host.new_blank(&ctx, ModuleKind::Sheet).is_err());
    host.register_blank_creator(
        ModuleKind::Sheet,
        Box::new(|_, _recovery| {
            Ok(Box::new(DummyMod::raw(
                ModuleKind::Sheet,
                "Book1",
                false,
                None,
            )))
        }),
    );
    host.register_blank_creator(
        ModuleKind::Word,
        Box::new(|_, _recovery| {
            Ok(Box::new(DummyMod::raw(
                ModuleKind::Word,
                "Document 1",
                false,
                None,
            )))
        }),
    );
    assert!(host.has_blank_creator(ModuleKind::Sheet));
    assert!(!host.has_blank_creator(ModuleKind::Pdf));
    let sheet_id = host.new_blank(&ctx, ModuleKind::Sheet);
    let word_id = host.new_blank(&ctx, ModuleKind::Word);
    assert!(sheet_id.is_ok() && word_id.is_ok());
    assert_eq!(host.tab_count(), 2);
    assert_eq!(
        host.active_tab().map(|t| t.module.kind()),
        Some(ModuleKind::Word)
    );
}

#[test]
fn save_as_and_pending_flow_work() {
    let mut host = NexHostState::default();
    let ctx = egui::Context::default();
    let mut m = DummyMod::raw(ModuleKind::Word, "Untitled", true, None);
    m.save_as_pending = true;
    let pending_flag = Rc::clone(&m.pending_flag);
    let id = host.open_tab(Box::new(m));

    // Đóng tab dirty chưa có path -> giữ prompt, nhấn Lưu -> vào trạng thái Pending.
    assert!(!host.request_close_tab(id));
    host.save_then_close(id, &ctx);
    assert_eq!(host.tab_count(), 1);
    assert_eq!(host.saving, Some(id));

    // Đang chờ hộp thoại: poll_saving giữ tab lại.
    host.poll_saving(&ctx);
    assert_eq!(host.tab_count(), 1);

    // Hộp thoại trả lời xong: logic cập nhật dirty=false và poll_saving đóng tab.
    pending_flag.set(false);
    host.run_logic_all(&ctx);
    host.poll_saving(&ctx);
    assert_eq!(host.tab_count(), 0);
    assert_eq!(host.saving, None);
}

#[test]
fn save_as_active_triggers_save_as_even_with_existing_path() {
    let mut host = NexHostState::default();
    let ctx = egui::Context::default();
    let dir = temp_test_dir("save-as-recent");
    host.set_data_dir(Some(dir.clone()));

    let mut m = DummyMod::raw(ModuleKind::Sheet, "Old", true, Some("old.xlsx"));
    m.save_ok = true;
    host.open_tab(Box::new(m));
    host.save_as_active(&ctx);
    assert_eq!(
        host.active_tab().and_then(|t| t.module.file_path()),
        Some(Path::new("saved_as.xlsx"))
    );
    assert_eq!(
        host.recent_files().first().map(PathBuf::as_path),
        Some(Path::new("saved_as.xlsx"))
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn json_persistence_escapes_quotes_and_backslashes() {
    let paths = vec![
        PathBuf::from(r#"C:\Users\Khanh\Báo cáo "Q1"\sheet.xlsx"#),
        PathBuf::from("/tmp/plain\tname.docx"),
    ];
    let encoded_recent = persistence::encode_recent_json(&paths);
    let decoded_recent = persistence::parse_recent_json(&encoded_recent);
    assert_eq!(
        decoded_recent,
        Some(persistence::RecentFiles {
            paths: paths.clone()
        })
    );

    let session = SessionSnapshot {
        tabs: paths,
        active_index: 1,
    };
    let encoded_session = persistence::encode_session_json(&session);
    let decoded_session = persistence::parse_session_json(&encoded_session);
    assert_eq!(decoded_session, Some(session));
}

#[test]
fn default_trait_methods_are_backward_compatible() {
    let mut minimal = MinimalDefaultMod;
    let ctx = egui::Context::default();
    assert!(minimal.needs_background_logic());
    assert!(!minimal.accepts_dropped_files());
    assert!(!minimal.save_pending());
    assert!(matches!(minimal.save_as(&ctx), SaveOutcome::Failed(_)));
    minimal.set_parent_frame(None);
    with_parent_frame(|frame| assert!(frame.is_none()));
}

#[test]
fn recent_files_and_session_restore_persist_json() {
    let dir = temp_test_dir("persistence");
    let _ = std::fs::create_dir_all(&dir);
    let file_a = dir.join("one.xlsx");
    let file_b = dir.join("sub dir").join("two 'Q1'.docx");
    assert!(std::fs::write(&file_a, b"a").is_ok());
    if let Some(parent) = file_b.parent() {
        assert!(std::fs::create_dir_all(parent).is_ok());
    }
    assert!(std::fs::write(&file_b, b"b").is_ok());

    {
        let mut host = NexHostState::default();
        host.set_data_dir(Some(dir.clone()));
        host.register_opener(
            ModuleKind::Sheet,
            Box::new(|_, p, _| Ok(DummyMod::boxed(false, p.to_str()))),
        );
        host.register_opener(
            ModuleKind::Word,
            Box::new(|_, p, _| Ok(DummyMod::boxed(false, p.to_str()))),
        );
        let ctx = egui::Context::default();
        assert!(host.open_path(&ctx, &file_a).is_ok());
        assert!(host.open_path(&ctx, &file_b).is_ok());
        host.select_tab(0);
        assert_eq!(host.recent_files(), &[file_b.clone(), file_a.clone()]);
    }

    let mut restored = NexHostState::default();
    restored.set_data_dir(Some(dir.clone()));
    restored.register_opener(
        ModuleKind::Sheet,
        Box::new(|_, p, _| Ok(DummyMod::boxed(false, p.to_str()))),
    );
    restored.register_opener(
        ModuleKind::Word,
        Box::new(|_, p, _| Ok(DummyMod::boxed(false, p.to_str()))),
    );
    let ctx = egui::Context::default();
    let errs = restored.restore_session(&ctx);
    assert!(errs.is_empty());
    assert_eq!(restored.tab_count(), 2);
    assert_eq!(restored.active_index(), 0);
    assert_eq!(restored.open_paths(), vec![file_a, file_b.clone()]);
    assert_eq!(restored.recent_files().first(), Some(&file_b));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tab_cycling_and_shortcuts_work() {
    let mut host = NexHostState::default();
    let _a = host.open_tab(DummyMod::boxed(false, Some("a.docx")));
    let _b = host.open_tab(DummyMod::boxed(false, Some("b.docx")));
    let _c = host.open_tab(DummyMod::boxed(false, Some("c.docx")));
    assert_eq!(host.active_index(), 2);

    host.cycle_tab(true);
    assert_eq!(host.active_index(), 0);
    host.cycle_tab(false);
    assert_eq!(host.active_index(), 2);
    host.cycle_tab(false);
    assert_eq!(host.active_index(), 1);
}

#[test]
fn window_title_reflects_active_tab_and_dirty() {
    assert_eq!(format_window_title(None), "NexOffice");
    assert_eq!(
        format_window_title(Some(("BaoCao.xlsx", false))),
        "BaoCao.xlsx — NexOffice"
    );
    assert_eq!(
        format_window_title(Some(("BaoCao.xlsx", true))),
        "*BaoCao.xlsx — NexOffice"
    );
    assert_eq!(
        format_window_title(Some(("", true))),
        "*Chưa đặt tên — NexOffice"
    );
}

#[test]
fn background_tab_logic_respects_needs_background_logic() {
    let mut host = NexHostState::default();
    let ctx = egui::Context::default();

    let mut bg_skip = DummyMod::raw(ModuleKind::Sheet, "Sheet", false, None);
    bg_skip.needs_bg_logic = false;
    let skip_calls = Rc::clone(&bg_skip.logic_calls);

    let mut bg_keep = DummyMod::raw(ModuleKind::Pdf, "Pdf", false, None);
    bg_keep.needs_bg_logic = true;
    let keep_calls = Rc::clone(&bg_keep.logic_calls);

    let active = DummyMod::raw(ModuleKind::Word, "Active", false, None);
    let active_calls = Rc::clone(&active.logic_calls);

    host.open_tab(Box::new(bg_skip));
    host.open_tab(Box::new(bg_keep));
    host.open_tab(Box::new(active));

    host.run_logic_all(&ctx);
    host.run_logic_all(&ctx);

    assert_eq!(skip_calls.get(), 0);
    assert_eq!(keep_calls.get(), 2);
    assert_eq!(active_calls.get(), 2);
}

#[derive(Debug)]
struct TestDroppedFile(PathBuf);

impl egui::DroppedFile for TestDroppedFile {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        Ok(Vec::new())
    }
}

#[test]
fn conditional_drag_and_drop_routing() {
    let ctx = egui::Context::default();
    let mut host = NexHostState::default();
    host.tab_bar_rect = Some(egui::Rect::from_min_max(
        egui::pos2(0.0, 0.0),
        egui::pos2(1280.0, 32.0),
    ));

    // Tab đang mở nhận tệp kéo-thả (vd: PdfCraft chèn ảnh/trang).
    let mut accepting = DummyMod::raw(ModuleKind::Pdf, "Doc.pdf", false, Some("doc.pdf"));
    accepting.accepts_drops = true;
    let received = Rc::clone(&accepting.received_drops);
    host.open_tab(Box::new(accepting));

    // 1. Thả vào vùng nội dung -> module nhận, host không lấy.
    let mut raw_body = egui::RawInput::default();
    raw_body
        .events
        .push(egui::Event::PointerMoved(egui::pos2(200.0, 200.0)));
    raw_body
        .dropped_files
        .push(std::sync::Arc::new(TestDroppedFile(PathBuf::from(
            "insert.png",
        ))));
    host.raw_input_hook(&ctx, &mut raw_body);
    assert_eq!(received.get(), 1);
    assert!(host.pending_drops.is_empty());

    // 2. Thả lên thanh tab -> host lấy để mở tab mới, module không nhận.
    let mut raw_tabbar = egui::RawInput::default();
    raw_tabbar
        .events
        .push(egui::Event::PointerMoved(egui::pos2(120.0, 12.0)));
    raw_tabbar
        .dropped_files
        .push(std::sync::Arc::new(TestDroppedFile(PathBuf::from(
            "other.pdf",
        ))));
    host.raw_input_hook(&ctx, &mut raw_tabbar);
    assert_eq!(received.get(), 1);
    assert_eq!(host.pending_drops, vec![PathBuf::from("other.pdf")]);

    // 3. Tab không nhận kéo-thả -> host luôn lấy dù thả ở vùng nội dung.
    host.pending_drops.clear();
    let non_accepting = DummyMod::raw(ModuleKind::Sheet, "Book1", false, None);
    let non_acc_drops = Rc::clone(&non_accepting.received_drops);
    host.open_tab(Box::new(non_accepting));
    let mut raw_sheet = egui::RawInput::default();
    raw_sheet
        .events
        .push(egui::Event::PointerMoved(egui::pos2(400.0, 400.0)));
    raw_sheet
        .dropped_files
        .push(std::sync::Arc::new(TestDroppedFile(PathBuf::from(
            "book2.xlsx",
        ))));
    host.raw_input_hook(&ctx, &mut raw_sheet);
    assert_eq!(non_acc_drops.get(), 0);
    assert_eq!(host.pending_drops, vec![PathBuf::from("book2.xlsx")]);
}

#[test]
fn language_switch_persists_and_propagates_to_tabs() {
    let dir = temp_test_dir("nexoffice-lang");
    let ctx = egui::Context::default();
    let mut host = NexHostState::default();
    host.set_data_dir(Some(dir.clone()));

    let langs = Rc::new(RefCell::new(Vec::<String>::new()));
    struct LangMod(Rc<RefCell<Vec<String>>>);
    impl NexDocumentModule for LangMod {
        fn kind(&self) -> ModuleKind {
            ModuleKind::Word
        }
        fn title(&self) -> &str {
            "Lang"
        }
        fn is_dirty(&self) -> bool {
            false
        }
        fn file_path(&self) -> Option<&Path> {
            None
        }
        fn logic(&mut self, _ctx: &egui::Context) {}
        fn ui(&mut self, _ui: &mut egui::Ui) {}
        fn set_language(&mut self, pref: &str) {
            self.0.borrow_mut().push(pref.to_string());
        }
    }

    host.open_tab(Box::new(LangMod(Rc::clone(&langs))));
    host.set_language(&ctx, HostLanguage::Vi);
    assert_eq!(host.effective_language(), "vi");
    assert_eq!(langs.borrow().as_slice(), &["auto", "vi"]);

    // Tab mở mới cũng kế thừa cấu hình ngôn ngữ hiện hành của host.
    host.open_tab(Box::new(LangMod(Rc::clone(&langs))));
    assert_eq!(langs.borrow().last().map(String::as_str), Some("vi"));

    let mut reloaded = NexHostState::default();
    reloaded.set_data_dir(Some(dir.clone()));
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(reloaded.language(), HostLanguage::Vi);
    assert_eq!(
        persistence::resolve_system_language_for_tag(Some("vi-VN")),
        "vi"
    );
    assert_eq!(
        persistence::resolve_system_language_for_tag(Some("en-US")),
        "en"
    );
}

#[test]
fn raw_input_hook_preserves_vietnamese_ime_and_telex_text() {
    let ctx = egui::Context::default();
    let mut host = NexHostState::default();
    let captured = Rc::new(RefCell::new(Vec::<egui::Event>::new()));

    struct ImeMod(Rc<RefCell<Vec<egui::Event>>>);
    impl NexDocumentModule for ImeMod {
        fn kind(&self) -> ModuleKind {
            ModuleKind::Word
        }
        fn title(&self) -> &str {
            "IME"
        }
        fn is_dirty(&self) -> bool {
            false
        }
        fn file_path(&self) -> Option<&Path> {
            None
        }
        fn logic(&mut self, _ctx: &egui::Context) {}
        fn ui(&mut self, _ui: &mut egui::Ui) {}
        fn raw_input_hook(&mut self, _ctx: &egui::Context, raw: &mut egui::RawInput) {
            self.0.borrow_mut().extend(raw.events.iter().cloned());
        }
    }

    host.open_tab(Box::new(ImeMod(Rc::clone(&captured))));
    let mut raw = egui::RawInput::default();
    raw.events.push(egui::Event::Ime(egui::ImeEvent::Preedit {
        text: "a".to_string(),
        active_range_chars: None,
    }));
    raw.events.push(egui::Event::Ime(egui::ImeEvent::Commit(
        "Tiếng Việt".to_string(),
    )));
    raw.events.push(egui::Event::Text("Xin chào".to_string()));
    host.raw_input_hook(&ctx, &mut raw);

    let got = captured.borrow();
    assert_eq!(got.len(), 3);
    assert!(matches!(&got[1], egui::Event::Ime(egui::ImeEvent::Commit(s)) if s == "Tiếng Việt"));
    assert!(matches!(&got[2], egui::Event::Text(s) if s == "Xin chào"));
}

#[test]
fn missing_file_modal_opens_and_prunes_recent() {
    let dir = temp_test_dir("missing_modal");
    let missing = dir.join("deleted.docx");
    let mut host = NexHostState::default();
    host.set_data_dir(Some(dir.clone()));
    host.recent_files.push(missing.clone());
    let _ = persistence::save_recent_to(&dir, &host.recent_files);
    host.register_opener(
        ModuleKind::Word,
        Box::new(|_ctx, path, _recovery| {
            Err(format!(
                "{}: The system cannot find the file specified.",
                path.display()
            ))
        }),
    );

    let ctx = egui::Context::default();
    assert!(host.open_path_or_notice(&ctx, &missing).is_none());
    assert_eq!(host.missing_file_modal.as_deref(), Some(missing.as_path()));
    assert!(host.recent_files().is_empty());
    assert!(persistence::load_recent_from(&dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ocr_download_poll_and_installed_check() {
    let dir = temp_test_dir("ocr_poll");
    std::fs::create_dir_all(&dir).unwrap();
    let mut host = NexHostState::default();
    host.set_ocr_models_dir(Some(dir.clone()));
    assert!(!host.settings_modal.ocr_installed);

    std::fs::write(dir.join("text-detection.onnx"), b"det").unwrap();
    host.refresh_ocr_installed();
    assert!(!host.settings_modal.ocr_installed);

    std::fs::write(dir.join("text-recognition.onnx"), b"rec").unwrap();
    let ctx = egui::Context::default();

    // Ok path
    let (tx, rx) = std::sync::mpsc::channel();
    host.ocr_rx = Some(rx);
    let _ = tx.send(Ok("OK msg".to_string()));
    host.poll_ocr_download(&ctx);
    assert!(host.ocr_rx.is_none());
    assert!(host.settings_modal.ocr_installed);
    assert_eq!(
        host.settings_modal.ocr_status,
        Some(Ok("OK msg".to_string()))
    );

    // Err path
    let (tx, rx) = std::sync::mpsc::channel();
    host.ocr_rx = Some(rx);
    let _ = tx.send(Err("fail".to_string()));
    host.poll_ocr_download(&ctx);
    assert_eq!(
        host.settings_modal.ocr_status,
        Some(Err("fail".to_string()))
    );

    // Disconnected path
    let (tx, rx) = std::sync::mpsc::channel();
    host.ocr_rx = Some(rx);
    drop(tx);
    host.poll_ocr_download(&ctx);
    assert!(host.ocr_rx.is_none());
    assert!(matches!(host.settings_modal.ocr_status, Some(Err(_))));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reopen_closed_tab_and_move_tab_preserve_active() {
    let mut host = NexHostState::default();
    let ctx = egui::Context::default();
    host.register_opener(
        ModuleKind::Word,
        Box::new(|_ctx, path, _recovery| Ok(DummyMod::boxed(false, path.to_str()))),
    );
    let a = host.open_path(&ctx, Path::new("C:/a.docx")).unwrap();
    let b = host.open_path(&ctx, Path::new("C:/b.docx")).unwrap();
    let c = host.open_path(&ctx, Path::new("C:/c.docx")).unwrap();
    host.select_tab(1);
    assert_eq!(host.active_tab().map(|t| t.id), Some(b));

    host.move_tab(1, 0);
    assert_eq!(host.active_tab().map(|t| t.id), Some(b));
    assert_eq!(host.tabs[0].id, b);
    assert_eq!(host.tabs[1].id, a);
    assert_eq!(host.tabs[2].id, c);

    host.force_close_tab(c);
    assert_eq!(host.closed_tabs.len(), 1);
    let reopened = host.reopen_last_closed_tab(&ctx).unwrap();
    assert!(reopened.is_some());
    assert!(host.closed_tabs.is_empty());
}

#[test]
fn recovery_dir_is_per_tab_and_removed_on_clean_close() {
    let dir = temp_test_dir("recovery_tabs");
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen_in_opener = seen.clone();
    let mut host = NexHostState::default();
    host.set_data_dir(Some(dir.clone()));
    host.register_opener(
        ModuleKind::Word,
        Box::new(move |_, p, recovery| {
            seen_in_opener
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(recovery.map(Path::to_path_buf));
            Ok(DummyMod::boxed(false, p.to_str()))
        }),
    );
    let ctx = egui::Context::default();
    let a = host.open_path(&ctx, Path::new("C:/a.docx")).unwrap();
    let _b = host.open_path(&ctx, Path::new("C:/b.docx")).unwrap();
    let dirs = seen
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    assert_eq!(dirs.len(), 2);
    let (dir_a, dir_b) = (dirs[0].clone().unwrap(), dirs[1].clone().unwrap());
    assert_ne!(dir_a, dir_b);
    assert!(dir_a.starts_with(dir.join("recovery").join("word")));
    assert!(dir_a.is_dir() && dir_b.is_dir());

    host.force_close_tab(a);
    assert!(!dir_a.exists());
    assert!(dir_b.is_dir());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pinned_files_persist_and_survive_clear_recent() {
    let dir = temp_test_dir("pinned_files");
    let p = dir.join("Important.docx");
    let r = dir.join("Temp.xlsx");
    let mut host = NexHostState::default();
    host.set_data_dir(Some(dir.clone()));
    host.recent_files = vec![p.clone(), r.clone()];
    host.toggle_pin_recent(&p);
    assert_eq!(host.pinned_files(), std::slice::from_ref(&p));

    host.clear_recent_files();
    assert!(host.recent_files().is_empty());
    assert_eq!(host.pinned_files(), std::slice::from_ref(&p));

    let mut reloaded = NexHostState::default();
    reloaded.set_data_dir(Some(dir.clone()));
    assert_eq!(reloaded.pinned_files(), std::slice::from_ref(&p));

    reloaded.toggle_pin_recent(&p);
    assert!(reloaded.pinned_files().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn home_view_mode_persists_in_settings() {
    let dir = temp_test_dir("home_view_persist");
    let settings = HostSettings {
        home_view: HomeViewPref::List,
        ..HostSettings::default()
    };
    persistence::save_settings_to(&dir, &settings).unwrap();
    let loaded = persistence::load_settings_from(&dir);
    assert_eq!(loaded.home_view, HomeViewPref::List);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn leftover_recovery_is_reopened_and_kept_until_resolved() {
    let dir = temp_test_dir("recovery_orphan");
    let old = dir.join("recovery").join("word").join("tab-5");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("copy.bin"), b"unsaved").unwrap();
    let mut host = NexHostState::default();
    host.set_data_dir(Some(dir.clone()));
    host.register_blank_creator(
        ModuleKind::Word,
        Box::new(|_, _| Ok(DummyMod::boxed(false, None))),
    );
    let ctx = egui::Context::default();
    assert_eq!(host.open_recovery_tabs(&ctx), 1);
    // Tab đang giữ khóa nên không mở lần hai.
    assert_eq!(host.open_recovery_tabs(&ctx), 0);
    let id = host.tabs[0].id;
    host.force_close_tab(id);
    assert!(old.join("copy.bin").exists());
    // Module đã xử lý xong bản sao thì thư mục được dọn.
    assert_eq!(host.open_recovery_tabs(&ctx), 1);
    std::fs::remove_file(old.join("copy.bin")).unwrap();
    let id = host.tabs[0].id;
    host.force_close_tab(id);
    assert!(!old.exists());
    let _ = std::fs::remove_dir_all(&dir);
}
