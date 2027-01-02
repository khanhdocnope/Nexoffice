//! Tab lifecycle block of NexHostState, split from lib.rs.
use super::*;

impl NexHostState {
    pub(crate) fn alloc_tab_id(&mut self) -> TabId {
        let id = TabId(self.next_id);
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    pub fn open_tab(&mut self, module: Box<dyn NexDocumentModule>) -> TabId {
        let id = self.alloc_tab_id();
        self.open_tab_with_id(id, module, None)
    }

    pub(crate) fn open_tab_with_id(
        &mut self,
        id: TabId,
        mut module: Box<dyn NexDocumentModule>,
        recovery_dir: Option<PathBuf>,
    ) -> TabId {
        module.set_language(self.settings.language.as_pref());
        if let Some((_, _, dark)) = self.applied_theme
            && let Some((pref, mod_dark)) = self.resolve_module_theme(dark)
        {
            module.set_theme(pref, mod_dark);
        }
        if let Some(path) = module.file_path() {
            persistence::record_recent_path(&mut self.recent_files, path);
        }
        self.tabs.push(TabEntry {
            id,
            module,
            recovery_lock: None,
            recovery_adopted: false,
            recovery_dir,
        });
        if let Some(tab) = self.tabs.last_mut() {
            tab.recovery_lock = tab.recovery_dir.as_deref().and_then(recovery::claim);
        }
        self.active_index = self.tabs.len().saturating_sub(1);
        self.home_active = false;
        self.persist_recent_and_session();
        id
    }

    pub fn register_opener(&mut self, kind: ModuleKind, opener: OpenerFn) {
        self.openers.insert(kind, opener);
    }

    pub fn register_blank_creator(&mut self, kind: ModuleKind, creator: BlankCreatorFn) {
        self.blank_creators.insert(kind, creator);
    }

    pub fn has_blank_creator(&self, kind: ModuleKind) -> bool {
        self.blank_creators.contains_key(&kind)
    }

    /// `<data_dir>/recovery/<kind>`.
    fn recovery_root(&self, kind: ModuleKind) -> Option<PathBuf> {
        let kind_slug = match kind {
            ModuleKind::Sheet => "sheet",
            ModuleKind::Deck => "deck",
            ModuleKind::Word => "word",
            ModuleKind::Pdf => "pdf",
        };
        Some(self.data_dir.as_ref()?.join("recovery").join(kind_slug))
    }

    /// Thư mục recovery riêng cho một tab sắp tạo, tạo sẵn trên đĩa. `None` khi host không có
    /// `data_dir` hoặc tạo thư mục thất bại.
    pub(crate) fn prepare_recovery_dir(&self, kind: ModuleKind, id: TabId) -> Option<PathBuf> {
        let dir = self.recovery_root(kind)?.join(recovery::unique_name(id.0));
        std::fs::create_dir_all(&dir).ok()?;
        Some(dir)
    }

    /// Mở một tab trống cho mỗi bản khôi phục còn sót của lần chạy trước. Trả về số tab đã mở.
    /// Loại chưa có blank creator hoặc mở lỗi thì giữ nguyên dữ liệu trên đĩa.
    pub fn open_recovery_tabs(&mut self, ctx: &egui::Context) -> usize {
        let mut opened = 0;
        for kind in [
            ModuleKind::Word,
            ModuleKind::Pdf,
            ModuleKind::Deck,
            ModuleKind::Sheet,
        ] {
            let Some(root) = self.recovery_root(kind) else {
                continue;
            };
            if !self.blank_creators.contains_key(&kind) {
                continue;
            }
            for (dir, lock) in recovery::orphans(&root) {
                let id = self.alloc_tab_id();
                let Some(creator) = self.blank_creators.get(&kind) else {
                    continue;
                };
                let Ok(module) = creator(ctx, Some(&dir)) else {
                    continue;
                };
                self.open_tab_with_id(id, module, None);
                if let Some(tab) = self.tabs.last_mut() {
                    tab.recovery_dir = Some(dir);
                    tab.recovery_lock = Some(lock);
                    tab.recovery_adopted = true;
                    opened += 1;
                }
            }
        }
        if opened > 0 {
            self.notice = Some(
                "Có bản chưa lưu từ lần trước. Word và PowerPoint: mở File › Recover trong tab vừa tạo."
                    .to_string(),
            );
        }
        opened
    }

    /// Tạo tài liệu trống mới theo `ModuleKind` đã đăng ký.
    pub fn new_blank(&mut self, ctx: &egui::Context, kind: ModuleKind) -> Result<TabId, String> {
        if !self.blank_creators.contains_key(&kind) {
            return Err(format!("Chưa hỗ trợ tạo mới cho module {kind:?}"));
        }
        let id = self.alloc_tab_id();
        let recovery_dir = self.prepare_recovery_dir(kind, id);
        let result = {
            let creator = self
                .blank_creators
                .get(&kind)
                .ok_or_else(|| format!("Chưa hỗ trợ tạo mới cho module {kind:?}"))?;
            creator(ctx, recovery_dir.as_deref())
        };
        let module = match result {
            Ok(module) => module,
            Err(err) => {
                if let Some(dir) = recovery_dir.as_ref() {
                    let _ = std::fs::remove_dir_all(dir);
                }
                return Err(err);
            }
        };
        Ok(self.open_tab_with_id(id, module, recovery_dir))
    }

    pub fn set_home_active(&mut self, active: bool) {
        self.home_active = active || self.tabs.is_empty();
    }

    /// Thông tin tài liệu của tab đang hoạt động (cho agent ngoài qua pipe), nếu có tab.
    pub fn active_document_info(&self) -> Option<ActiveDocumentInfo> {
        let tab = self.tabs.get(self.active_index)?;
        Some(ActiveDocumentInfo {
            kind: tab.module.kind(),
            title: tab.module.title().to_string(),
            path: tab.module.file_path().map(|p| p.to_path_buf()),
            dirty: tab.module.is_dirty(),
        })
    }

    /// Văn bản rút gọn của tài liệu đang hoạt động (cho agent ngoài qua pipe), nếu module hỗ trợ.
    pub fn read_active_text(&self) -> Option<String> {
        self.tabs
            .get(self.active_index)?
            .module
            .document_text_hint()
    }

    /// Phác thảo cấu trúc của tài liệu đang hoạt động (cho agent ngoài qua pipe).
    pub fn active_outline(&self) -> String {
        self.tabs
            .get(self.active_index)
            .map(|t| t.module.document_outline())
            .unwrap_or_default()
    }

    /// Tìm theo từ khóa trong tài liệu đang hoạt động; trả về các dòng kết quả đã giới hạn.
    pub fn search_active_text(&self, query: &str) -> String {
        self.tabs
            .get(self.active_index)
            .map(|t| t.module.search_active(query))
            .unwrap_or_default()
    }

    /// Đổi vị trí tab `from` sang `to` nhưng vẫn giữ nguyên tab đang hoạt động.
    pub fn move_tab(&mut self, from: usize, to: usize) {
        let len = self.tabs.len();
        if from >= len || to >= len || from == to {
            return;
        }
        let active_id = self.tabs.get(self.active_index).map(|t| t.id);
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        if let Some(id) = active_id
            && let Some(pos) = self.tabs.iter().position(|t| t.id == id)
        {
            self.active_index = pos;
        }
        let _ = self.save_session();
    }

    /// Mở lại tab có đường dẫn tệp vừa đóng gần nhất (`Ctrl+Shift+T`).
    pub fn reopen_last_closed_tab(&mut self, ctx: &egui::Context) -> Result<Option<TabId>, String> {
        let Some(path) = self.closed_tabs.pop() else {
            return Ok(None);
        };
        let id = self.open_path(ctx, &path)?;
        Ok(Some(id))
    }

    pub fn active_tab(&self) -> Option<&TabEntry> {
        self.tabs.get(self.active_index)
    }

    pub fn active_index(&self) -> usize {
        self.active_index
    }

    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    pub fn select_tab(&mut self, idx: usize) {
        if idx < self.tabs.len() {
            self.home_active = false;
            if self.active_index != idx {
                self.active_index = idx;
                let _ = self.save_session();
            }
        }
    }

    /// Chuyển tab kế tiếp (`forward = true`, Ctrl+Tab) hoặc trước đó (`forward = false`, Ctrl+Shift+Tab).
    pub fn cycle_tab(&mut self, forward: bool) {
        let count = self.tabs.len();
        if count == 0 {
            return;
        }
        self.home_active = false;
        if count == 1 {
            return;
        }
        self.active_index = if forward {
            (self.active_index + 1) % count
        } else if self.active_index == 0 {
            count - 1
        } else {
            self.active_index - 1
        };
        let _ = self.save_session();
    }
}
