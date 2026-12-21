//! Ghi kết quả ra Excel: cột A đường dẫn đầy đủ, cột B link xem trên Google Drive.

use crate::quet::KetQuaQuet;
use rust_xlsxwriter::{Format, Url, Workbook, XlsxError};
use std::path::{Path, PathBuf};

/// Excel cho tối đa 65.530 link bấm được trên một sheet, nên chia sheet theo số dòng này.
const DONG_MOI_SHEET: usize = 65_000;

pub fn ghi(kq: &KetQuaQuet, goc: &Path, ra: &Path) -> Result<usize, XlsxError> {
    let mut wb = Workbook::new();
    let dam = Format::new().set_bold();
    let chunks: Vec<_> = kq.files.chunks(DONG_MOI_SHEET).collect();
    let so_sheet = chunks.len().max(1);

    for (i, phan) in chunks.iter().enumerate() {
        let ws = wb.add_worksheet();
        ws.set_name(if so_sheet == 1 { "Link".to_string() } else { format!("Link {}", i + 1) })?;
        ws.write_string_with_format(0, 0, "Đường dẫn file PDF", &dam)?;
        ws.write_string_with_format(0, 1, "Link xem trên Google Drive", &dam)?;
        ws.set_column_width(0, 110)?;
        ws.set_column_width(1, 75)?;
        ws.set_freeze_panes(1, 0)?;
        for (r, f) in phan.iter().enumerate() {
            let row = r as u32 + 1;
            ws.write_string(row, 0, f.duong_dan.to_string_lossy())?;
            if let Some(link) = &f.link {
                ws.write_url(row, 1, Url::new(link))?;
            }
        }
        ws.autofilter(0, 0, phan.len() as u32, 1)?;
    }

    let ws = wb.add_worksheet();
    ws.set_name("Thông tin")?;
    ws.set_column_width(0, 28)?;
    ws.set_column_width(1, 110)?;
    let co_link = kq.files.iter().filter(|f| f.link.is_some()).count();
    let dong = [
        ("Thư mục", goc.to_string_lossy().to_string()),
        ("Số file PDF", kq.files.len().to_string()),
        ("Có link", co_link.to_string()),
        ("Chưa có link", (kq.files.len() - co_link).to_string()),
        ("Số thư mục con", kq.so_thu_muc.to_string()),
    ];
    for (r, (k, v)) in dong.iter().enumerate() {
        ws.write_string_with_format(r as u32, 0, *k, &dam)?;
        ws.write_string(r as u32, 1, v)?;
    }

    wb.save(ra)?;
    Ok(so_sheet)
}

/// Desktop/link_<tên thư mục>.xlsx; nếu đã có thì thêm (2), (3)... để không ghi đè.
pub fn ten_file_ra(goc: &Path) -> PathBuf {
    let home = std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let desktop = home.join("Desktop");
    let thu_muc = if desktop.is_dir() { desktop } else { home };
    let ten = goc
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "drive".into());
    let mut p = thu_muc.join(format!("link_{ten}.xlsx"));
    let mut n = 2;
    while p.exists() {
        p = thu_muc.join(format!("link_{ten} ({n}).xlsx"));
        n += 1;
    }
    p
}
