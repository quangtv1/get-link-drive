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
    // Mã gốc My Drive / Shared drive dài 19 ký tự, mã file / thư mục thường khoảng 33.
    let hop_le = (15..=80).contains(&ma.len())
        && ma.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    hop_le.then(|| ma.to_string())
}

/// Thư mục gốc của My Drive và của mỗi Shared drive có mã dạng `0A…` dài 19 ký tự;
/// thư mục thường (kể cả "Other computers") có mã dài hơn.
fn la_ma_goc_o(ma: &str) -> bool {
    ma.len() <= 22 && ma.starts_with("0A")
}

/// Ổ Drive chứa thư mục được chọn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OKiemTra {
    MyDrive,
    SharedDrive(String),
}

impl std::fmt::Display for OKiemTra {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            OKiemTra::MyDrive => write!(f, "My Drive"),
            OKiemTra::SharedDrive(t) => write!(f, "Shared drive \"{t}\""),
        }
    }
}

/// Kiểm tra thư mục nằm trong My Drive hoặc một Shared drive của Google Drive for Desktop.
/// Đi ngược lên các thư mục cha có mã Drive; thư mục trên cùng có mã phải là gốc My Drive / Shared drive.
pub fn kiem_tra_drive(goc: &Path) -> Result<OKiemTra, String> {
    const KHONG_PHAI: &str = "Thư mục này không nằm trong Google Drive (My Drive hoặc Shared drives).\nHãy chọn thư mục trong ổ Google Drive for Desktop, và kiểm tra Google Drive đang chạy.";
    // macOS: thư mục chép từ Drive ra ngoài vẫn giữ mã cũ, nên phải nằm trong ổ Google Drive mới tính.
    if cfg!(target_os = "macos") && !goc.ancestors().any(la_goc_tai_khoan) {
        return Err(KHONG_PHAI.into());
    }
    if doc_ma(goc).is_none() {
        // Gốc tài khoản / thư mục "Shared drives" / "Other computers": bản thân không có mã nhưng con có mã.
        let con_co_ma = std::fs::read_dir(goc)
            .map(|d| d.flatten().take(50).any(|e| e.path().is_dir() && doc_ma(&e.path()).is_some()))
            .unwrap_or(false);
        return Err(if con_co_ma {
            "Đây là thư mục chứa các ổ (gốc tài khoản, \"Shared drives\" hoặc \"Other computers\"), chưa phải một ổ cụ thể.\nHãy chọn My Drive, một Shared drive, hoặc thư mục bên trong.".into()
        } else {
            KHONG_PHAI.into()
        });
    }
    let mut tren = goc.to_path_buf();
    while let Some(cha) = tren.parent() {
        if doc_ma(cha).is_none() {
            break;
        }
        tren = cha.to_path_buf();
    }
    let ma = doc_ma(&tren).unwrap_or_default();
    if !la_ma_goc_o(&ma) {
        return Err("Thư mục này thuộc \"Other computers\" (bản sao lưu máy tính), không phải My Drive hay Shared drive.".into());
    }
    let ten = tren.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    // My Drive nằm ngay dưới gốc tài khoản; Shared drive nằm trong thư mục "Shared drives".
    let cha = tren.parent();
    let la_my_drive = cha.is_none_or(|c| c.parent().is_none() || la_goc_tai_khoan(c));
    Ok(if la_my_drive { OKiemTra::MyDrive } else { OKiemTra::SharedDrive(ten) })
}

/// Gốc tài khoản Drive: macOS ~/Library/CloudStorage/GoogleDrive-<email>; Windows là gốc ổ đĩa (G:\).
fn la_goc_tai_khoan(p: &Path) -> bool {
    p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("GoogleDrive-"))
        && p.parent().and_then(|c| c.file_name()).is_some_and(|n| n == "CloudStorage")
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

/// Quét song song: duyệt cây thư mục nhiều luồng (jwalk), rồi đọc dung lượng và mã Drive
/// của từng file cũng song song (rayon). Lấy dung lượng ở bước sau để việc duyệt chỉ đọc danh sách tên.
pub fn quet(goc: &Path, tien_do: Arc<TienDo>) -> KetQuaQuet {
    let bat_dau = Instant::now();
    let mut paths = Vec::new();
    let mut so_thu_muc: usize = 0;
    let mut loi_doc = Vec::new();

    for entry in jwalk::WalkDir::new(goc).skip_hidden(false).sort(false) {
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
        let ft = entry.file_type();
        if ft.is_dir() {
            so_thu_muc += 1;
            continue;
        }
        let ten = entry.file_name().to_string_lossy();
        let la_pdf = ten.to_lowercase().ends_with(".pdf") && !ten.starts_with("._");
        if ft.is_file() && la_pdf {
            paths.push(entry.path());
            tien_do.da_tim.fetch_add(1, AO::Relaxed);
        }
    }
    paths.par_sort_by(|a, b| so_sanh_tu_nhien(&a.to_string_lossy(), &b.to_string_lossy()));

    let doc: Vec<(FilePdf, u64)> = paths
        .into_par_iter()
        .map(|duong_dan| {
            // Đã hủy: bỏ qua phần còn lại (kết quả sẽ bị bỏ, không ghi Excel).
            let (link, co) = if tien_do.da_huy() {
                (None, 0)
            } else {
                (doc_ma(&duong_dan).map(|m| link_xem(&m)), std::fs::symlink_metadata(&duong_dan).map(|m| m.len()).unwrap_or(0))
            };
            tien_do.da_doc.fetch_add(1, AO::Relaxed);
            (FilePdf { duong_dan, link }, co)
        })
        .collect();
    let tong_dung_luong = doc.iter().map(|(_, c)| c).sum();

    KetQuaQuet {
        files: doc.into_iter().map(|(f, _)| f).collect(),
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
