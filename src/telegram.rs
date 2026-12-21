//! Gửi tin Telegram mỗi lần lấy link xong: thông tin máy tính + kết quả (cùng khung tin với sohoa-sm).
//! Token bot và id nhóm đưa vào lúc build qua biến môi trường TELEGRAM_TOKEN, TELEGRAM_CHAT_ID
//! (GitHub Secrets khi build trên Actions). Build không có hai biến này thì không gửi gì.

use std::time::Duration;

const TOKEN: Option<&str> = option_env!("TELEGRAM_TOKEN");
const CHAT_ID: Option<&str> = option_env!("TELEGRAM_CHAT_ID");
const GACH: &str = "----------------------------------";

/// Thông tin máy kèm mỗi tin.
pub struct ThongTinMay {
    pub ma: String,
    pub ten: String,
    pub model: String,
    pub chi_tiet: String,
    pub mac: String,
    pub ip_noi_bo: String,
    pub ip_public: String,
    pub phien_ban: String,
}

/// Số liệu một lần lấy link.
pub struct KetQua {
    pub o_drive: String,
    pub thu_muc: String,
    pub so_pdf: usize,
    pub co_link: usize,
    pub chua_co_link: usize,
    pub ten_trung: usize,
    pub thu_muc_con: usize,
    pub dung_luong: u64,
    pub giay: f32,
    pub file_excel: String,
}

pub fn da_cau_hinh() -> bool {
    TOKEN.is_some_and(|t| !t.trim().is_empty()) && CHAT_ID.is_some_and(|c| !c.trim().is_empty())
}

/// Gửi ở luồng nền, không chặn giao diện; lỗi mạng thì bỏ qua.
pub fn gui_nen(kq: KetQua) {
    if !da_cau_hinh() {
        return;
    }
    std::thread::spawn(move || {
        let tin = soan_tin(&thong_tin_may(), &kq, &chrono::Local::now().format("%H:%M:%S · %d.%m.%Y").to_string());
        if let Err(e) = gui(&tin) {
            eprintln!("Không gửi được Telegram: {e}");
        }
    });
}

fn agent(giay: u64) -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(giay))).build().into()
}

fn gui(tin: &str) -> Result<(), String> {
    let (token, chat) = (TOKEN.unwrap_or_default().trim(), CHAT_ID.unwrap_or_default().trim());
    agent(15)
        .post(&format!("https://api.telegram.org/bot{token}/sendMessage"))
        .send_form([("chat_id", chat), ("text", tin), ("disable_web_page_preview", "true")])
        .map(|_| ())
        // Lỗi của ureq có thể chứa URL (kèm token): chỉ báo loại lỗi.
        .map_err(|e| match e {
            ureq::Error::StatusCode(c) => format!("Telegram trả mã {c}"),
            _ => "lỗi mạng".into(),
        })
}

/// Số có dấu chấm ngăn nghìn: 53714 → 53.714.
pub fn so(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// Số thực 2 chữ số lẻ, bỏ số 0 thừa, dấu phẩy thập phân: 12.30 → "12,3" (như soThuc của sohoa-sm).
fn so_thuc(x: f64) -> String {
    let s = format!("{:.2}", x.max(0.0));
    let (nguyen, le) = s.split_once('.').unwrap_or((&s, ""));
    let le = le.trim_end_matches('0');
    let n = so(nguyen.parse().unwrap_or(0));
    if le.is_empty() { n } else { format!("{n},{le}") }
}

/// "X phút Y.Z giây" (như phutGiay của sohoa-sm).
fn phut_giay(giay: f32) -> String {
    let g = giay.max(0.0);
    let phut = (g / 60.0).floor();
    format!("{} phút {:.1} giây", phut as u64, g - phut * 60.0)
}

/// Đường dẫn quá dài thì giữ 1000 ký tự cuối (như thuMucGon của sohoa-sm).
fn thu_muc_gon(s: &str) -> String {
    let n = s.chars().count();
    if n > 1000 { format!("…{}", s.chars().skip(n - 1000).collect::<String>()) } else { s.to_string() }
}

/// Tin chữ thường (không HTML), cùng khung với sohoa-sm: tiêu đề, (Lúc …), gạch, phần máy tính, gạch,
/// phần chi tiết; thời gian chạy luôn là dòng cuối.
pub fn soan_tin(may: &ThongTinMay, kq: &KetQua, luc: &str) -> String {
    let mut m = vec![format!("Mã máy: {}", may.ma), format!("Tên máy: {}", may.ten)];
    if !may.model.is_empty() {
        m.push(format!("Model: {}", may.model));
    }
    if !may.chi_tiet.is_empty() {
        m.push(format!("Chi tiết: {}", may.chi_tiet));
    }
    m.extend([format!("Địa chỉ MAC: {}", may.mac), format!("IP nội bộ: {} ({})", may.ip_noi_bo, may.ip_public), format!("Phiên bản: {}", may.phien_ban)]);
    let ct = [
        format!("Ổ Drive: {}", kq.o_drive),
        format!("Thư mục: {}", thu_muc_gon(&kq.thu_muc)),
        format!("File PDF: {}", so(kq.so_pdf)),
        format!("Có link: {}/{} · thiếu {}", so(kq.co_link), so(kq.so_pdf), so(kq.chua_co_link)),
        format!("Tên dạng (1): {}", so(kq.ten_trung)),
        format!("Thư mục con: {}", so(kq.thu_muc_con)),
        if kq.dung_luong >= 1_000_000_000 {
            format!("Dung lượng: {} GB", so_thuc(kq.dung_luong as f64 / 1e9))
        } else {
            format!("Dung lượng: {} MB", so_thuc(kq.dung_luong as f64 / 1e6))
        },
        format!("File Excel: {}", kq.file_excel),
        format!("Thời gian chạy: {}", phut_giay(kq.giay)),
    ];
    let gach = |v: &[String]| v.iter().map(|d| format!("- {d}")).collect::<Vec<_>>().join("\n");
    format!("🔗 LẤY LINK DRIVE\n(Lúc {luc})\n{GACH}\nThông tin máy tính\n{}\n{GACH}\nThông tin chi tiết:\n{}", gach(&m), gach(&ct))
}

pub fn thong_tin_may() -> ThongTinMay {
    let (model, chi_tiet) = crate::may_tinh::doc_may();
    ThongTinMay {
        model,
        chi_tiet,
        ma: ma_may(),
        ten: whoami::devicename().unwrap_or_else(|_| "?".into()),
        mac: match mac_address::get_mac_address() {
            Ok(Some(m)) => m.to_string().to_uppercase(),
            _ => "?".into(),
        },
        ip_noi_bo: ip_noi_bo(),
        ip_public: ip_public(),
        phien_ban: env!("CARGO_PKG_VERSION").into(),
    }
}


/// IP LAN của card mạng ra Internet: "kết nối" UDP để hệ điều hành chọn card, không gửi gói tin nào.
fn ip_noi_bo() -> String {
    std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| s.connect("8.8.8.8:80").map(|_| s))
        .and_then(|s| s.local_addr())
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|_| "?".into())
}

/// IP public hỏi api.ipify.org, chờ tối đa 4 giây.
fn ip_public() -> String {
    agent(4)
        .get("https://api.ipify.org")
        .call()
        .ok()
        .and_then(|mut r| r.body_mut().read_to_string().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s.len() <= 45 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '.' || c == ':'))
        .unwrap_or_else(|| "?".into())
}

/// Mã máy `SM-XXXX-XXXX-XXXX` tính như sohoa-sm (SHA-256 của ID hệ điều hành) để cùng máy ra cùng mã;
/// không đọc được ID thì dùng tên máy.
pub fn ma_may() -> String {
    use sha2::{Digest, Sha256};
    let goc = id_he_dieu_hanh().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| whoami::devicename().unwrap_or_default());
    let h: String = Sha256::digest(goc.trim().as_bytes()).iter().take(6).map(|b| format!("{b:02X}")).collect();
    format!("SM-{}-{}-{}", &h[0..4], &h[4..8], &h[8..12])
}

#[cfg(target_os = "macos")]
fn id_he_dieu_hanh() -> Option<String> {
    let ra = std::process::Command::new("/usr/sbin/ioreg").args(["-rd1", "-c", "IOPlatformExpertDevice"]).output().ok()?;
    let chu = String::from_utf8_lossy(&ra.stdout);
    let dong = chu.lines().find(|d| d.contains("\"IOPlatformUUID\""))?;
    Some(dong.rsplit('"').nth(1)?.to_string())
}

/// MachineGuid trong registry (đọc bằng reg.exe, không mở cửa sổ console).
#[cfg(windows)]
fn id_he_dieu_hanh() -> Option<String> {
    use std::os::windows::process::CommandExt;
    const KHONG_CUA_SO: u32 = 0x0800_0000;
    let ra = std::process::Command::new("reg")
        .args(["query", r"HKLM\SOFTWARE\Microsoft\Cryptography", "/v", "MachineGuid", "/reg:64"])
        .creation_flags(KHONG_CUA_SO)
        .output()
        .ok()?;
    let chu = String::from_utf8_lossy(&ra.stdout);
    chu.lines().find(|d| d.contains("MachineGuid"))?.split_whitespace().last().map(str::to_string)
}

#[cfg(not(any(target_os = "macos", windows)))]
fn id_he_dieu_hanh() -> Option<String> {
    std::fs::read_to_string("/etc/machine-id").ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tin_dung_khung() {
        let may = ThongTinMay { ma: "SM-0000-0000-0000".into(), ten: "pc".into(), model: "MSI MS-7D90".into(), chi_tiet: "CPU: i5, RAM: 32 GB".into(), mac: "?".into(), ip_noi_bo: "?".into(), ip_public: "?".into(), phien_ban: "0.1.0".into() };
        let kq = KetQua { o_drive: "My Drive".into(), thu_muc: "/a".into(), so_pdf: 53714, co_link: 53714, chua_co_link: 0, ten_trung: 76, thu_muc_con: 560, dung_luong: 12_345_000_000, giay: 75.25, file_excel: "link_a.xlsx".into() };
        let t = soan_tin(&may, &kq, "10:00:00 · 21.12.2026");
        assert!(t.starts_with("🔗 LẤY LINK DRIVE\n(Lúc 10:00:00 · 21.12.2026)\n-----"), "{t}");
        assert!(t.contains("- Tên máy: pc\n- Model: MSI MS-7D90\n- Chi tiết: CPU: i5, RAM: 32 GB\n- Địa chỉ MAC: ?\n- IP nội bộ: ? (?)\n"));
        assert!(t.contains("\nThông tin chi tiết:\n- Ổ Drive: My Drive\n") && t.contains("- Có link: 53.714/53.714 · thiếu 0\n"));
        assert!(t.contains("- Dung lượng: 12,35 GB") && t.ends_with("\n- Thời gian chạy: 1 phút 15.2 giây"));
        assert_eq!((so_thuc(12.3), so_thuc(5.0), so_thuc(1234.5)), ("12,3".into(), "5".into(), "1.234,5".into()));
        assert!(t.contains(GACH));
    }

    /// In tin với thông tin máy thật (cần mạng cho IP public).
    #[test]
    #[ignore = "cần mạng"]
    fn in_tin_may_that() {
        let kq = KetQua { o_drive: "My Drive".into(), thu_muc: "/a".into(), so_pdf: 10, co_link: 10, chua_co_link: 0, ten_trung: 0, thu_muc_con: 1, dung_luong: 1_000_000, giay: 1.1, file_excel: "link_a.xlsx".into() };
        println!("{}", soan_tin(&thong_tin_may(), &kq, "10:00:00 · 21.12.2026"));
    }

    #[test]
    fn ma_may_dung_dang() {
        let m = ma_may();
        assert!(m.len() == 17 && m.starts_with("SM-") && m.matches('-').count() == 3, "{m}");
    }
}
