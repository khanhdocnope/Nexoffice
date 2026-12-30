use super::*;
use std::time::Duration;

fn temp_dir(label: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!(
        "nexoffice_home_test_{}_{}_{}",
        label,
        std::process::id(),
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    let _ = std::fs::create_dir_all(&base);
    base
}

#[test]
fn scan_folder_filters_supported_docs_and_search_matches() {
    let dir = temp_dir("scan");
    let _ = std::fs::write(dir.join("Quarterly.docx"), b"a");
    let _ = std::fs::write(dir.join("Sales.xlsx"), b"b");
    let _ = std::fs::write(dir.join("Review.pptx"), b"c");
    let _ = std::fs::write(dir.join("Manual.pdf"), b"d");
    let _ = std::fs::write(dir.join("ignore.png"), b"e");

    let scanned = scan_folder(&dir);
    assert_eq!(scanned.len(), 4);

    let sheets = filter_entries(&scanned, "", HomeFilter::Kind(ModuleKind::Sheet));
    assert_eq!(sheets.len(), 1);
    assert_eq!(sheets[0].name, "Sales.xlsx");

    let by_name = filter_entries(&scanned, "quart", HomeFilter::All);
    assert_eq!(by_name.len(), 1);
    assert_eq!(by_name[0].kind, ModuleKind::Word);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn format_relative_time_formats_en_and_vi() {
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(10 * 86_400);
    assert_eq!(
        format_relative_time_from(now, Some(now - Duration::from_secs(15)), true),
        "Just now"
    );
    assert_eq!(
        format_relative_time_from(now, Some(now - Duration::from_secs(2 * 3600)), true),
        "2 h ago"
    );
    assert_eq!(
        format_relative_time_from(now, Some(now - Duration::from_secs(3 * 86_400)), false),
        "3 ngày trước"
    );
}

#[test]
fn thumbnail_cache_invalidates_on_mtime_change_and_manual_clear() {
    let path = PathBuf::from("C:/docs/a.pdf");
    let t1 = SystemTime::UNIX_EPOCH + Duration::from_secs(100);
    let t2 = SystemTime::UNIX_EPOCH + Duration::from_secs(200);
    let mut state = HomeState::default();
    state
        .thumbs
        .insert(path.clone(), (Some(t1), ThumbState::Unavailable));
    assert!(state.thumbs.contains_key(&path));
    let ctx = egui::Context::default();
    assert!(state.request_thumbnail(&ctx, &path, Some(t1)).is_none());
    state.thumb_provider = Some(Arc::new(|_| None));
    let _ = state.request_thumbnail(&ctx, &path, Some(t2));
    assert!(matches!(
        state.thumbs.get(&path),
        Some((Some(m), ThumbState::Pending)) if *m == t2
    ));

    state
        .thumbs
        .insert(path.clone(), (Some(t2), ThumbState::Unavailable));
    state.invalidate_thumbnail(&path);
    assert!(!state.thumbs.contains_key(&path));
}

#[test]
fn recent_entries_pin_to_top_without_duplicates() {
    let a = PathBuf::from("C:/docs/a.docx");
    let b = PathBuf::from("C:/docs/b.xlsx");
    let entries = recent_entries(&[a.clone(), b.clone()], &[b.clone()]);
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].path, b);
    assert_eq!(entries[1].path, a);
}
