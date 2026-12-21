//! 5 thư mục lấy link gần nhất kèm kết quả lần đó (để xem lại không cần quét), lưu JSON ở thư mục dữ liệu của app.

use crate::BaoCao;
use std::path::PathBuf;

const TOI_DA: usize = 5;

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Muc {
    /// "HH:MM · dd.mm.yyyy"
    pub luc: String,
    pub bao_cao: BaoCao,
}

/// macOS: ~/Library/Application Support/get-link-drive; Windows: %APPDATA%\get-link-drive; khác: ~/.config/get-link-drive.
fn tep() -> Option<PathBuf> {
    let goc = if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA")?)
    } else if cfg!(target_os = "macos") {
        PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support")
    } else {
        PathBuf::from(std::env::var_os("HOME")?).join(".config")
    };
    Some(goc.join("get-link-drive").join("gan-day.json"))
}

/// Đọc danh sách; tệp hỏng hoặc chưa có → rỗng.
pub fn doc() -> Vec<Muc> {
    let mut ds: Vec<Muc> = tep().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    ds.truncate(TOI_DA);
    ds
}

/// Đưa lần mới lên đầu (bỏ lần cũ cùng thư mục), giữ 5 mục.
fn chen(ds: &mut Vec<Muc>, m: Muc) {
    ds.retain(|x| x.bao_cao.goc != m.bao_cao.goc);
    ds.insert(0, m);
    ds.truncate(TOI_DA);
}

/// Thêm lần lấy link vừa xong rồi ghi ra đĩa; lỗi ghi thì bỏ qua (chỉ mất danh sách gần đây).
pub fn them(ds: &mut Vec<Muc>, m: Muc) {
    chen(ds, m);
    if let (Some(p), Ok(b)) = (tep(), serde_json::to_vec(ds)) {
        let _ = p.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(p, b);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(t: &str) -> Muc {
        let bao_cao = BaoCao {
            goc: t.into(),
            file_ra: "x.xlsx".into(),
            tong: 2,
            co_link: 1,
            khong_link: vec!["a.pdf".into()],
            trung_ten: vec![],
            so_thu_muc: 0,
            dung_luong: 0,
            loi_doc: vec![],
            so_sheet: 1,
            o: "My Drive".into(),
            giay: 0.5,
        };
        Muc { luc: "x".into(), bao_cao }
    }

    #[test]
    fn moi_len_dau_khong_trung_toi_da_5_va_doc_lai_duoc() {
        let mut ds = Vec::new();
        for t in ["a", "b", "c", "d", "e", "f", "c"] {
            chen(&mut ds, m(t));
        }
        let goc: Vec<String> = ds.iter().map(|x| x.bao_cao.goc.display().to_string()).collect();
        assert_eq!(goc, ["c", "f", "e", "d", "b"]);
        let lai: Vec<Muc> = serde_json::from_slice(&serde_json::to_vec(&ds).unwrap()).unwrap();
        assert_eq!((lai.len(), lai[0].bao_cao.khong_link.len(), lai[0].bao_cao.o.as_str()), (5, 1, "My Drive"));
    }
}
