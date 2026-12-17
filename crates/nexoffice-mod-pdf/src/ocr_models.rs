//! Quản lý cài đặt và kiểm tra mô hình OCR cho PdfCraft trong NexOffice (`G7`):
//! - Mặc định chạy hoàn toàn ngoại tuyến (0 kết nối mạng tự động).
//! - Hỗ trợ cài đặt 100% từ thư mục cục bộ (`install_models_from_dir`) và kiểm SHA-256 nghiêm ngặt.
//! - Hỗ trợ ngoại lệ tải có kiểm soát (`download_models_with_consent`): chỉ chạy khi người dùng
//!   đồng ý rõ ràng, tải từ đúng 2 URL tác giả cố định, xác minh SHA-256 trước khi lưu vào thư mục
//!   dữ liệu NexOffice (`%LOCALAPPDATA%\NexOffice\pdf\models`), không gửi bất kỳ telemetry/dữ liệu nào.

use std::io::Read as _;
use std::path::{Path, PathBuf};

use pdfcraft_ocr::{
    DETECTION_MODEL, DETECTION_MODEL_SHA256, Models, RECOGNITION_MODEL, RECOGNITION_MODEL_SHA256,
};
use sha2::{Digest as _, Sha256};

/// URL tải mô hình phát hiện chữ cố định (tác giả `ocrs`, CC-BY-SA-4.0).
pub const DETECTION_MODEL_URL: &str =
    "https://ocrs-models.s3-accelerate.amazonaws.com/text-detection.onnx";
/// URL tải mô hình nhận dạng chữ cố định (tác giả `ocrs`, CC-BY-SA-4.0).
pub const RECOGNITION_MODEL_URL: &str =
    "https://ocrs-models.s3-accelerate.amazonaws.com/text-recognition.onnx";

/// Giới hạn tối đa kích thước mỗi tệp mô hình khi đọc/tải (128 MiB).
const MAX_MODEL_BYTES: usize = 128 * 1024 * 1024;
const TESSDATA_VI_FILE: &str = "vie.traineddata";

/// Kết quả kiểm tra/cài đặt mô hình OCR.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelInstallReport {
    pub models_dir: PathBuf,
    pub installed_tessdata_vi: bool,
}

/// Thư mục lưu mô hình OCR mặc định của NexOffice (`%LOCALAPPDATA%\NexOffice\pdf\models`).
pub fn default_models_dir() -> Option<PathBuf> {
    crate::default_data_dir().map(|d| d.join("models"))
}

/// Đăng ký thư mục chứa mô hình vào [`Models::find`] để mọi lần nhận diện sau chạy ngoại tuyến.
pub fn register_models_dir(dir: &Path) {
    Models::register_extra_dir(dir.to_path_buf());
}

/// Kiểm tra bộ mô hình ONNX (và SHA-256) đã sẵn sàng trong `dir` chưa.
pub fn models_ready_in(dir: &Path) -> bool {
    let Some(found) = Models::in_dir(dir) else {
        return false;
    };
    let Ok(det) = std::fs::read(&found.detection) else {
        return false;
    };
    let Ok(rec) = std::fs::read(&found.recognition) else {
        return false;
    };
    verify_model_pair(&det, &rec).is_ok()
}

/// Tính chuỗi hex SHA-256 chữ thường cho `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Xác minh SHA-256 cặp tệp `text-detection.onnx` và `text-recognition.onnx`.
pub fn verify_model_pair(detection_bytes: &[u8], recognition_bytes: &[u8]) -> Result<(), String> {
    let det_hash = sha256_hex(detection_bytes);
    if det_hash != DETECTION_MODEL_SHA256 {
        return Err(format!(
            "SHA-256 không khớp cho {DETECTION_MODEL}: nhận {det_hash}, mong đợi {DETECTION_MODEL_SHA256}"
        ));
    }
    let rec_hash = sha256_hex(recognition_bytes);
    if rec_hash != RECOGNITION_MODEL_SHA256 {
        return Err(format!(
            "SHA-256 không khớp cho {RECOGNITION_MODEL}: nhận {rec_hash}, mong đợi {RECOGNITION_MODEL_SHA256}"
        ));
    }
    Ok(())
}

/// Cài đặt mô hình OCR 100% ngoại tuyến từ thư mục cục bộ `source_dir` vào `target_dir`
/// (yêu cầu cặp `.onnx` khớp SHA-256; nếu có `vie.traineddata` sẽ chép thêm vào `tessdata/`).
pub fn install_models_from_dir(
    source_dir: &Path,
    target_dir: &Path,
) -> Result<ModelInstallReport, String> {
    let det_path = source_dir.join(DETECTION_MODEL);
    let rec_path = source_dir.join(RECOGNITION_MODEL);
    let det_bytes = read_bounded(&det_path)?;
    let rec_bytes = read_bounded(&rec_path)?;
    verify_model_pair(&det_bytes, &rec_bytes)?;

    write_atomic(&target_dir.join(DETECTION_MODEL), &det_bytes)?;
    write_atomic(&target_dir.join(RECOGNITION_MODEL), &rec_bytes)?;
    let installed_tessdata_vi = copy_optional_vi_tessdata(source_dir, target_dir)?;
    register_models_dir(target_dir);
    Ok(ModelInstallReport {
        models_dir: target_dir.to_path_buf(),
        installed_tessdata_vi,
    })
}

/// Ngoại lệ có kiểm soát: chỉ tải cặp mô hình `ocrs` một lần khi `user_consented == true`.
/// Mọi lần sau chạy ngoại tuyến từ `target_dir`. Không gửi dữ liệu người dùng, chỉ HTTP GET thuần.
pub fn download_models_with_consent(
    user_consented: bool,
    target_dir: &Path,
) -> Result<ModelInstallReport, String> {
    if !user_consented {
        return Err(
            "Đã hủy tải mô hình OCR: cần người dùng xác nhận đồng ý trước khi kết nối mạng."
                .to_string(),
        );
    }
    let det_bytes = fetch_fixed_url(DETECTION_MODEL_URL)?;
    let rec_bytes = fetch_fixed_url(RECOGNITION_MODEL_URL)?;
    verify_model_pair(&det_bytes, &rec_bytes)?;

    write_atomic(&target_dir.join(DETECTION_MODEL), &det_bytes)?;
    write_atomic(&target_dir.join(RECOGNITION_MODEL), &rec_bytes)?;
    register_models_dir(target_dir);
    Ok(ModelInstallReport {
        models_dir: target_dir.to_path_buf(),
        installed_tessdata_vi: target_dir.join("tessdata").join(TESSDATA_VI_FILE).is_file(),
    })
}

fn fetch_fixed_url(url: &str) -> Result<Vec<u8>, String> {
    if url != DETECTION_MODEL_URL && url != RECOGNITION_MODEL_URL {
        return Err("URL mô hình OCR không nằm trong danh sách cố định được phép.".to_string());
    }
    let response = ureq::get(url)
        .call()
        .map_err(|e| format!("Không tải được {url}: {e}"))?;
    let mut reader = response
        .into_body()
        .into_reader()
        .take((MAX_MODEL_BYTES + 1) as u64);
    let mut buf = Vec::new();
    reader
        .read_to_end(&mut buf)
        .map_err(|e| format!("Lỗi đọc luồng tải {url}: {e}"))?;
    if buf.len() > MAX_MODEL_BYTES {
        return Err(format!(
            "Tệp tải từ {url} vượt quá giới hạn {MAX_MODEL_BYTES} byte"
        ));
    }
    Ok(buf)
}

fn read_bounded(path: &Path) -> Result<Vec<u8>, String> {
    let meta =
        std::fs::metadata(path).map_err(|e| format!("Không đọc được {}: {e}", path.display()))?;
    if meta.len() > MAX_MODEL_BYTES as u64 {
        return Err(format!(
            "Tệp {} vượt quá giới hạn {MAX_MODEL_BYTES} byte",
            path.display()
        ));
    }
    std::fs::read(path).map_err(|e| format!("Không đọc được {}: {e}", path.display()))
}

fn copy_optional_vi_tessdata(source_dir: &Path, target_dir: &Path) -> Result<bool, String> {
    let candidates = [
        source_dir.join(TESSDATA_VI_FILE),
        source_dir.join("tessdata").join(TESSDATA_VI_FILE),
    ];
    let Some(src) = candidates.into_iter().find(|p| p.is_file()) else {
        return Ok(false);
    };
    let bytes = read_bounded(&src)?;
    write_atomic(&target_dir.join("tessdata").join(TESSDATA_VI_FILE), &bytes)?;
    Ok(true)
}

fn write_atomic(target: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Không tạo được thư mục {}: {e}", parent.display()))?;
    }
    let name = target
        .file_name()
        .and_then(std::ffi::OsStr::to_str)
        .unwrap_or("model.bin");
    let tmp = target.with_file_name(format!("{name}.{}.tmp", std::process::id()));
    std::fs::write(&tmp, bytes)
        .map_err(|e| format!("Không ghi được tệp tạm {}: {e}", tmp.display()))?;
    if let Err(err) = std::fs::rename(&tmp, target) {
        let _ = std::fs::remove_file(&tmp);
        std::fs::write(target, bytes)
            .map_err(|w| format!("Không lưu được {}: {err}; {w}", target.display()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TempDir(PathBuf);

    impl TempDir {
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

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn consent_required_before_any_download() -> Result<(), String> {
        let dir = TempDir::new("nexoffice-ocr-consent")?;
        let err = download_models_with_consent(false, dir.path());
        assert!(err.is_err());
        assert!(!models_ready_in(dir.path()));
        Ok(())
    }

    #[test]
    fn verify_and_offline_install_reject_corrupt_sha256() -> Result<(), String> {
        let src = TempDir::new("nexoffice-ocr-src")?;
        let dst = TempDir::new("nexoffice-ocr-dst")?;
        std::fs::write(src.path().join(DETECTION_MODEL), b"corrupt-det")
            .map_err(|e| e.to_string())?;
        std::fs::write(src.path().join(RECOGNITION_MODEL), b"corrupt-rec")
            .map_err(|e| e.to_string())?;

        let err = install_models_from_dir(src.path(), dst.path());
        assert!(err.is_err());
        assert!(!dst.path().join(DETECTION_MODEL).exists());
        assert_eq!(pdfcraft_ocr::tesseract::language_code("vi"), "vie");
        Ok(())
    }

    #[test]
    fn register_extra_dir_surfaces_models_in_search_dirs() -> Result<(), String> {
        let dir = TempDir::new("nexoffice-ocr-search")?;
        register_models_dir(dir.path());
        assert!(Models::search_dirs().iter().any(|p| p == dir.path()));
        Ok(())
    }
}
