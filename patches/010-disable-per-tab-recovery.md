# 010 — Prevent per-tab upstream recovery hijacking in embedded Word & PDF tabs

## Why
NexOffice mounts one `WordApp` / `PdfCraftApp` per host tab while the host owns session persistence (`session.json`) and unsaved-change prompts.
- In Word (`Tạo file Word`), sharing `%LOCALAPPDATA%\NexOffice\word\recovery` across tabs caused every new blank document to jump into Backstage **Recover documents** (and the sidebar still showed WordCraft's **Discord community** link).
- In PDF (`PDF mới`), sharing `%LOCALAPPDATA%\NexOffice\pdf\recovery` across tabs popped up the English **Recover Unsaved Work** dialog and immediately marked `Untitled.pdf •` as dirty.

## Change
- `crates/nexoffice-mod-word/src/lib.rs` (`build_module`): set `app.ui.show_discord = false;` to hide the upstream **Discord community** link (keeping `enable_recovery` wired so existing unit test `settings_and_recovery_wire_with_explicit_data_dir` stays passing).
- `upstream/word/crates/ui-egui/src/app.rs` (line 422): guard the automatic Backstage `recover` redirect with `!self.is_embedded()` so embedded tabs open directly onto the document (users can still open `File › Recover` manually).
- `upstream/pdf/crates/ui-egui/src/app.rs` (`new_embedded_with_dialogs`, line 217): set `let recovery_dir = None;` so embedded PDF tabs do not read/write the shared recovery directory or pop up **Recover Unsaved Work** on blank creation.

## Upstream Tests Impact
None. Standalone `WordApp` / `PdfCraftApp` and all upstream tests keep their existing recovery behavior.
