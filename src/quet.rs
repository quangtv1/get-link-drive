//! Quét thư mục Google Drive for Desktop: tìm mọi file PDF và đọc mã file trên Drive.
//! Chỉ đọc thuộc tính của file, không tải nội dung và không sửa gì trên Drive.

use rayon::prelude::*;
use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering as AO};
use std::time::{Duration, Instant};

/// Một file PDF tìm được và link xem trên Drive (None nếu không đọc được mã).
pub struct FilePdf {
    pub duong_dan: PathBuf,
    pub link: Option<String>,
}

pub struct KetQuaQuet {
    pub files: Vec<FilePdf>,
    pub so_thu_muc: usize,
    pub tong_dung_luong: u64,
    pub loi_doc: Vec<String>,
    pub thoi_gian: Duration,
}

/// Tiến độ dùng chung giữa luồng quét và giao diện.
#[derive(Default)]
pub struct TienDo {
    pub da_tim: AtomicUsize,
    pub da_doc: AtomicUsize,
    /// Người dùng bấm Hủy: dừng quét sớm nhất có thể.
    pub huy: AtomicBool,
}

impl TienDo {
    pub fn da_huy(&self) -> bool {
        self.huy.load(AO::Relaxed)
    }
}

/// Đọc mã file Drive. macOS: thuộc tính mở rộng; Windows: luồng dữ liệu phụ `user.drive.id`.
pub fn doc_ma(path: &Path) -> Option<String> {
    #[cfg(target_os = "macos")]
    let raw = xattr::get(path, "com.google.drivefs.item-id#S").ok()??;
    #[cfg(windows)]
    let raw = {
        let mut p = path.as_os_str().to_owned();
        p.push(":user.drive.id");
        std::fs::read(&p).ok()?
    };
    #[cfg(not(any(target_os = "macos", windows)))]
    let raw: Vec<u8> = {
        let _ = path;
        return None;
    };
    let ma = String::from_utf8_lossy(&raw);
    let ma = ma.trim_matches(|c: char| c == '\0' || c.is_whitespace());
    let hop_le = (25..=60).contains(&ma.len())
        && ma.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    hop_le.then(|| ma.to_string())
}

pub fn link_xem(ma: &str) -> String {
    format!("https://drive.google.com/file/d/{ma}/view")
}

/// So sánh theo số: "944.2.pdf" đứng trước "944.10.pdf".
pub fn so_sanh_tu_nhien(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let lay_so = |it: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut s = String::new();
                    while let Some(&ch) = it.peek().filter(|ch| ch.is_ascii_digit()) {
                        s.push(ch);
                        it.next();
                    }
                    s
                };
                let (s1, s2) = (lay_so(&mut x), lay_so(&mut y));
                let (t1, t2) = (s1.trim_start_matches('0'), s2.trim_start_matches('0'));
                let o = t1.len().cmp(&t2.len()).then_with(|| t1.cmp(t2));
                if o != Ordering::Equal {
                    return o;
                }
            }
            (Some(c), Some(d)) => {
                let o = c.to_lowercase().cmp(d.to_lowercase());
                if o != Ordering::Equal {
                    return o;
                }
                x.next();
                y.next();
            }
        }
    }
}

pub fn quet(goc: &Path, tien_do: Arc<TienDo>) -> KetQuaQuet {
    let bat_dau = Instant::now();
    let mut paths = Vec::new();
    let mut so_thu_muc: usize = 0;
    let mut tong_dung_luong: u64 = 0;
    let mut loi_doc = Vec::new();

    for entry in walkdir::WalkDir::new(goc) {
        if tien_do.da_huy() {
            break;
        }
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                loi_doc.push(e.to_string());
                continue;
            }
        };
        if entry.file_type().is_dir() {
            so_thu_muc += 1;
            continue;
        }
        let ten = entry.file_name().to_string_lossy();
        let la_pdf = ten.to_lowercase().ends_with(".pdf") && !ten.starts_with("._");
        if entry.file_type().is_file() && la_pdf {
            tong_dung_luong += entry.metadata().map(|m| m.len()).unwrap_or(0);
            paths.push(entry.into_path());
            tien_do.da_tim.fetch_add(1, AO::Relaxed);
        }
    }
    paths.sort_by(|a, b| so_sanh_tu_nhien(&a.to_string_lossy(), &b.to_string_lossy()));

    let files = paths
        .into_par_iter()
        .map(|duong_dan| {
            // Đã hủy: bỏ qua phần còn lại (kết quả sẽ bị bỏ, không ghi Excel).
            let link = if tien_do.da_huy() { None } else { doc_ma(&duong_dan).map(|m| link_xem(&m)) };
            tien_do.da_doc.fetch_add(1, AO::Relaxed);
            FilePdf { duong_dan, link }
        })
        .collect();

    KetQuaQuet {
        files,
        so_thu_muc: so_thu_muc.saturating_sub(1), // không tính thư mục gốc
        tong_dung_luong,
        loi_doc,
        thoi_gian: bat_dau.elapsed(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quet_tim_pdf_va_dung_khi_huy() {
        let d = std::env::temp_dir().join(format!("get-link-drive-test-{}", std::process::id()));
        std::fs::create_dir_all(d.join("H1/1")).unwrap();
        for f in ["H1/1/1.2.pdf", "H1/1/1.10.pdf", "H1/1/ghi-chu.txt", "H1/1/._1.2.pdf"] {
            std::fs::write(d.join(f), b"x").unwrap();
        }
        let kq = quet(&d, Arc::new(TienDo::default()));
        let ten: Vec<_> = kq.files.iter().map(|f| f.duong_dan.file_name().unwrap().to_string_lossy().to_string()).collect();
        assert_eq!(ten, ["1.2.pdf", "1.10.pdf"]);
        assert!(kq.files.iter().all(|f| f.link.is_none()), "file ngoài Drive không có link");

        let td = Arc::new(TienDo::default());
        td.huy.store(true, AO::Relaxed);
        assert!(quet(&d, td).files.is_empty(), "đã hủy thì không quét tiếp");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn sap_xep_theo_so() {
        let mut v = vec!["944.10.pdf", "944.2.pdf", "944.1.pdf", "H10/a", "H9/a"];
        v.sort_by(|a, b| so_sanh_tu_nhien(a, b));
        assert_eq!(v, ["944.1.pdf", "944.2.pdf", "944.10.pdf", "H9/a", "H10/a"]);
    }
}
