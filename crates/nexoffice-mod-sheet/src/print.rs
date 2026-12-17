//! Bộ điều hợp in ấn cục bộ (spooler hệ điều hành, không chặn luồng UI).
use gridcraft_ui_egui::printing::{Destination, Discover, Duplex, Printer, Settings, Submit};

static JOBS: std::sync::Mutex<Vec<std::thread::JoinHandle<()>>> = std::sync::Mutex::new(Vec::new());

/// Tìm kiếm máy in hệ thống trên một luồng nền.
pub fn discover() -> Discover {
    Box::new(|| {
        let (sender, receiver) = std::sync::mpsc::channel();
        let _ = std::thread::Builder::new()
            .name("nexoffice-sheet-print-discovery".into())
            .spawn(move || {
                let printers = craft_print::printers()
                    .into_iter()
                    .map(Printer::from)
                    .collect();
                let _ = sender.send(printers);
            });
        receiver
    })
}

/// Gửi tài liệu PDF tới máy in hệ thống trên một luồng nền.
pub fn submit() -> Submit {
    Box::new(|bytes, settings: Settings| {
        let (sender, receiver) = std::sync::mpsc::channel();
        let worker = std::thread::Builder::new()
            .name("nexoffice-sheet-print-submit".into())
            .spawn(move || {
                let job = craft_print::Job {
                    printer: match settings.destination {
                        Destination::Printer(name) => Some(name),
                        _ => None,
                    },
                    copies: settings.copies.clamp(1, 999),
                    collate: settings.collate,
                    duplex: settings.duplex.and_then(|value| match value {
                        Duplex::LongEdge => Some(craft_print::Duplex::LongEdge),
                        Duplex::ShortEdge => Some(craft_print::Duplex::ShortEdge),
                        Duplex::Off => Some(craft_print::Duplex::Off),
                        _ => None,
                    }),
                    grayscale: settings.grayscale,
                    scaling: craft_print::Scaling::ShrinkToFit,
                    title: "NexOffice Sheet".into(),
                    ..Default::default()
                };
                let _ = sender
                    .send(craft_print::submit(&bytes, &job).map_err(|error| error.to_string()));
            });
        if let Ok(worker) = worker {
            let mut jobs = JOBS
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            jobs.retain(|job| !job.is_finished());
            jobs.push(worker);
        }
        receiver
    })
}

/// Đợi các tiến trình gửi lệnh in đang chạy hoàn tất khi tắt ứng dụng.
pub fn finish_pending_jobs() {
    let workers = std::mem::take(
        &mut *JOBS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
    for worker in workers {
        let _ = worker.join();
    }
}
