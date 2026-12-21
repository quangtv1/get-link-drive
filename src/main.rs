//! Lấy link Google Drive: kéo thả, dán hoặc chọn thư mục Drive, xuất Excel
//! (cột A đường dẫn PDF, cột B link xem) rồi báo số liệu.
#![cfg_attr(windows, windows_subsystem = "windows")] // không mở cửa sổ đen trên Windows

mod gan_day;
mod giao_dien;
mod may_tinh;
mod quet;
mod telegram;
mod xuat_excel;

use eframe::egui;
use giao_dien::{self as gd, KieuNut};
use quet::{KetQuaQuet, TienDo};
use telegram::so;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, mpsc};

/// Báo cáo sau khi chạy xong, hiện trên màn hình (lưu kèm danh sách gần đây để xem lại).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct BaoCao {
    goc: PathBuf,
    file_ra: PathBuf,
    tong: usize,
    co_link: usize,
    khong_link: Vec<String>,
    trung_ten: Vec<String>,
    so_thu_muc: usize,
    dung_luong: u64,
    loi_doc: Vec<String>,
    so_sheet: usize,
    o: String,
    giay: f32,
}

enum TrangThai {
    Cho,
    DangChay { tien_do: Arc<TienDo>, nhan: mpsc::Receiver<Result<BaoCao, String>> },
    Xong(BaoCao),
    Loi(String),
    DaHuy,
}

struct App {
    duong_dan: String,
    trang_thai: TrangThai,
    gan_day: Vec<gan_day::Muc>,
    /// Đang hỏi quét lại / xem kết quả cũ cho mục gần đây thứ i.
    hoi: Option<usize>,
    /// Đang xem kết quả cũ (lấy lúc …), chưa quét lại.
    xem_cu: Option<String>,
}

fn main() -> eframe::Result {
    // Chạy không giao diện: get-link-drive <thư mục>  → in số liệu, ghi Excel ra Desktop.
    // Bỏ tham số "-psn_…" macOS cũ thêm vào khi mở app từ Finder.
    if let Some(dir) = std::env::args_os().nth(1).filter(|a| !a.to_string_lossy().starts_with("-psn")) {
        match chay(PathBuf::from(dir), Arc::new(TienDo::default())) {
            Ok(b) => println!(
                "PDF {} | co link {} | chua co link {} | ten (1) {} | thu muc con {} | {:.1} s | {}",
                b.tong, b.co_link, b.khong_link.len(), b.trung_ten.len(), b.so_thu_muc, b.giay, b.file_ra.display()
            ),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Lấy link Google Drive")
            .with_inner_size([860.0, 720.0])
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon/icon.png")).unwrap_or_default())
            .with_min_inner_size([640.0, 520.0])
            .with_drag_and_drop(true),
        // Mở cửa sổ giữa màn hình.
        centered: true,
        ..Default::default()
    };
    eframe::run_native(
        "Lấy link Google Drive",
        options,
        Box::new(|cc| {
            gd::cai_phong(&cc.egui_ctx);
            Ok(Box::new(App { duong_dan: String::new(), trang_thai: TrangThai::Cho, gan_day: gan_day::doc(), hoi: None, xem_cu: None }))
        }),
    )
}

fn chay(goc: PathBuf, tien_do: Arc<TienDo>) -> Result<BaoCao, String> {
    if !goc.is_dir() {
        return Err(format!("Không tìm thấy thư mục:\n{}", goc.display()));
    }
    let o = quet::kiem_tra_drive(&goc)?;
    let kq: KetQuaQuet = quet::quet(&goc, tien_do.clone());
    // Hủy giữa chừng: trả lỗi rỗng (giao diện hiểu là "Đã hủy"), không ghi Excel.
    if tien_do.da_huy() {
        return Err(String::new());
    }
    if kq.files.is_empty() {
        return Err(format!("Không có file PDF nào trong thư mục:\n{}", goc.display()));
    }
    let file_ra = xuat_excel::ten_file_ra(&goc);
    let so_sheet = xuat_excel::ghi(&kq, &goc, &file_ra).map_err(|e| format!("Không ghi được file Excel: {e}"))?;
    let ten = |p: &Path| p.strip_prefix(&goc).unwrap_or(p).display().to_string();
    Ok(BaoCao {
        tong: kq.files.len(),
        co_link: kq.files.iter().filter(|f| f.link.is_some()).count(),
        khong_link: kq.files.iter().filter(|f| f.link.is_none()).map(|f| ten(&f.duong_dan)).collect(),
        // Tên dạng "x (1).pdf" thường là bản sao do tải trùng lên Drive.
        trung_ten: kq
            .files
            .iter()
            .filter(|f| {
                let s = f.duong_dan.file_stem().unwrap_or_default().to_string_lossy().to_string();
                s.ends_with(')') && s.rsplit_once(" (").is_some_and(|(_, n)| n[..n.len() - 1].parse::<u32>().is_ok())
            })
            .map(|f| ten(&f.duong_dan))
            .collect(),
        so_thu_muc: kq.so_thu_muc,
        dung_luong: kq.tong_dung_luong,
        loi_doc: kq.loi_doc,
        so_sheet,
        o: o.to_string(),
        giay: kq.thoi_gian.as_secs_f32(),
        goc,
        file_ra,
    })
}

/// Một dòng thư mục gần đây: tên thư mục đậm, đường dẫn xám (xuống dòng), số liệu lần lấy; cả khung bấm được.
fn muc_gan_day(ui: &mut egui::Ui, m: &gan_day::Muc) -> egui::Response {
    let b = &m.bao_cao;
    let duong_dan = b.goc.display().to_string();
    let ten = b.goc.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| duong_dan.clone());
    let khung = egui::Frame::new().fill(egui::Color32::WHITE).stroke(egui::Stroke::new(1.0, gd::VIEN_NHAT)).corner_radius(8).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(&ten).font(gd::dam(15.0)).color(gd::CHU));
            let (chu, mau, nen) = if b.co_link == b.tong { ("Đủ link", gd::XANH_LA, gd::XANH_LA_NEN) } else { ("Thiếu link", gd::CAM, gd::CAM_NEN) };
            gd::chip(ui, chu, mau, nen);
        });
        ui.add(egui::Label::new(egui::RichText::new(&duong_dan).color(gd::CHU_PHU).size(12.5)).wrap_mode(egui::TextWrapMode::Wrap).selectable(false));
        ui.label(egui::RichText::new(format!("{} PDF · {} có link · {}", so(b.tong), so(b.co_link), m.luc)).color(gd::CHU_VUA).size(12.5));
    });
    let r = ui.interact(khung.response.rect, ui.scope_id().with(("gan_day", &duong_dan)), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    if r.hovered() {
        ui.painter().rect_stroke(khung.response.rect, 8, egui::Stroke::new(1.5, gd::XANH), egui::StrokeKind::Inside);
    }
    ui.add_space(2.0);
    r
}

fn mo(p: &Path) {
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(p).spawn();
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer").arg(p).spawn();
    #[cfg(not(any(target_os = "macos", windows)))]
    let _ = std::process::Command::new("xdg-open").arg(p).spawn();
}

fn danh_sach(ui: &mut egui::Ui, tieu_de: &str, ds: &[String]) {
    if ds.is_empty() {
        return;
    }
    egui::CollapsingHeader::new(egui::RichText::new(format!("{tieu_de} ({})", ds.len())).font(gd::dam(13.0))).show(ui, |ui| {
        for s in ds.iter().take(300) {
            ui.add(egui::Label::new(egui::RichText::new(s).font(gd::chu(12.5)).color(gd::CHU_VUA)).wrap_mode(egui::TextWrapMode::Wrap));
        }
        if ds.len() > 300 {
            ui.label(format!("… và {} mục khác", ds.len() - 300));
        }
    });
}


impl App {
    fn bat_dau(&mut self, ctx: &egui::Context) {
        let p = PathBuf::from(self.duong_dan.trim().trim_matches('"').trim_matches('\''));
        if !p.is_dir() {
            self.trang_thai = TrangThai::Loi(format!("Không tìm thấy thư mục:\n{}", p.display()));
            return;
        }
        self.xem_cu = None;
        let tien_do = Arc::new(TienDo::default());
        let (gui, nhan) = mpsc::channel();
        let (td, ctx2) = (tien_do.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = gui.send(chay(p, td));
            ctx2.request_repaint();
        });
        self.trang_thai = TrangThai::DangChay { tien_do, nhan };
    }
}

impl App {
    /// Hộp hỏi khi bấm thư mục gần đây: quét lại từ đầu, hay xem kết quả lần trước (không quét).
    fn hop_hoi(&mut self, ctx: &egui::Context) {
        let Some(i) = self.hoi.filter(|&i| i < self.gan_day.len()) else {
            self.hoi = None;
            return;
        };
        enum Chon {
            QuetLai,
            XemCu,
            Thoi,
        }
        let m = &self.gan_day[i];
        let r = egui::Modal::new(egui::Id::unique("hoi_gan_day"))
            .frame(egui::Frame::new().fill(egui::Color32::WHITE).corner_radius(16).inner_margin(24))
            .show(ctx, |ui| {
                ui.set_max_width(460.0);
                ui.label(egui::RichText::new("Thư mục đã lấy link").font(gd::dam(18.0)));
                ui.add(egui::Label::new(egui::RichText::new(m.bao_cao.goc.display().to_string()).color(gd::CHU_PHU)).wrap_mode(egui::TextWrapMode::Wrap));
                ui.add_space(4.0);
                ui.label(format!("Lần trước lúc {}: {} PDF, {} có link.", m.luc, so(m.bao_cao.tong), so(m.bao_cao.co_link)));
                ui.label(egui::RichText::new("Quét lại để lấy cả file người khác mới đẩy lên sau lần đó.").color(gd::CHU_PHU));
                ui.add_space(10.0);
                let mut c = None;
                ui.horizontal(|ui| {
                    if gd::nut(ui, "Quét lại", KieuNut::Chinh, true).clicked() {
                        c = Some(Chon::QuetLai);
                    }
                    if gd::nut(ui, "Xem kết quả cũ", KieuNut::Vien, true).clicked() {
                        c = Some(Chon::XemCu);
                    }
                    if gd::nut(ui, "Thôi", KieuNut::Vien, true).clicked() {
                        c = Some(Chon::Thoi);
                    }
                });
                c
            });
        let c = if r.should_close() { Some(Chon::Thoi) } else { r.inner };
        match c {
            Some(Chon::QuetLai) => {
                self.hoi = None;
                self.duong_dan = self.gan_day[i].bao_cao.goc.display().to_string();
                self.bat_dau(ctx);
            }
            Some(Chon::XemCu) => {
                self.hoi = None;
                let m = &self.gan_day[i];
                self.duong_dan = m.bao_cao.goc.display().to_string();
                self.xem_cu = Some(m.luc.clone());
                self.trang_thai = TrangThai::Xong(m.bao_cao.clone());
            }
            Some(Chon::Thoi) => self.hoi = None,
            None => {}
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
        let dang_chay = matches!(self.trang_thai, TrangThai::DangChay { .. });

        // Kéo thả: nhận thư mục; nếu thả file thì lấy thư mục chứa nó.
        let tha: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        if let (Some(p), false) = (tha.first(), dang_chay) {
            let dir = if p.is_dir() { p.clone() } else { p.parent().map(Path::to_path_buf).unwrap_or_default() };
            self.duong_dan = dir.display().to_string();
            self.bat_dau(ctx);
        }
        let dang_keo = ctx.input(|i| !i.raw.hovered_files.is_empty());

        if let TrangThai::DangChay { nhan, .. } = &self.trang_thai {
            if let Ok(r) = nhan.try_recv() {
                self.trang_thai = match r {
                    Ok(b) => {
                        // Mỗi lần lấy link xong: gửi Telegram thông tin máy + kết quả (luồng nền).
                        telegram::gui_nen(telegram::KetQua {
                            o_drive: b.o.clone(),
                            thu_muc: b.goc.display().to_string(),
                            so_pdf: b.tong,
                            co_link: b.co_link,
                            chua_co_link: b.khong_link.len(),
                            ten_trung: b.trung_ten.len(),
                            thu_muc_con: b.so_thu_muc,
                            dung_luong: b.dung_luong,
                            giay: b.giay,
                            file_excel: b.file_ra.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                        });
                        gan_day::them(&mut self.gan_day, gan_day::Muc { luc: chrono::Local::now().format("%H:%M · %d.%m.%Y").to_string(), bao_cao: b.clone() });
                        TrangThai::Xong(b)
                    }
                    Err(e) if e.is_empty() => TrangThai::DaHuy,
                    Err(e) => TrangThai::Loi(e),
                };
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(150));
            }
        }
        let dang_chay = matches!(self.trang_thai, TrangThai::DangChay { .. });

        self.hop_hoi(ctx);
        gd::thanh_dau(ui, "Lấy link Google Drive", "PDF → Excel: đường dẫn + link xem");
        egui::CentralPanel::default().frame(egui::Frame::new().fill(gd::NEN).inner_margin(20)).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                gd::tam(ui, |ui| {
                    ui.label(egui::RichText::new("Chọn thư mục").font(gd::dam(20.0)));
                    ui.label(egui::RichText::new("Lấy link xem của mọi file PDF trong thư mục và các thư mục con. App chỉ đọc, không sửa gì trên Drive.").color(gd::CHU_PHU));
                    let da_chon = !matches!(self.trang_thai, TrangThai::Cho) || !self.duong_dan.trim().is_empty();
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        // Ô đường dẫn kiêm ô kéo thả: viền xám mảnh 1 px, đang kéo thư mục qua cửa sổ thì viền và nền xanh.
                        // Hai nút sát phải, ô đường dẫn chiếm phần còn lại.
                        let khe = ui.spacing().item_spacing.x;
                        let co_x = da_chon && !dang_chay;
                        let rong_chinh = gd::rong_nut(ui, &["Lấy link", "Hủy", "Đang hủy…"]);
                        let rong_chon = gd::rong_nut(ui, &["Chọn"]);
                        let rong = ui.available_width() - rong_chinh - rong_chon - 2.0 * khe - if co_x { 36.0 + khe } else { 0.0 };
                        let r = egui::Frame::new()
                            .fill(if dang_keo { gd::XANH_NHAT } else { egui::Color32::WHITE })
                            .stroke(egui::Stroke::new(1.0, if dang_keo { gd::XANH } else { gd::VIEN }))
                            .corner_radius(6)
                            .inner_margin(egui::Margin::symmetric(12, 9))
                            .show(ui, |ui| {
                                let goi_y = if dang_keo { "Thả thư mục vào đây" } else { "Kéo thả thư mục vào đây, hoặc dán đường dẫn…" };
                                let o = egui::TextEdit::singleline(&mut self.duong_dan)
                                    .hint_text(egui::RichText::new(goi_y).color(if dang_keo { gd::XANH_DAM } else { gd::CHU_PHU }))
                                    .font(gd::chu(14.0))
                                    .frame(egui::Frame::NONE)
                                    .margin(egui::Margin::ZERO)
                                    .desired_width(rong - 26.0);
                                ui.add_enabled(!dang_chay, o)
                            })
                            .inner;
                        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                        // ✕: bỏ thư mục đang chọn và kết quả trên màn hình để chọn thư mục khác.
                        if co_x && gd::nut_dong(ui, "Bỏ thư mục này, chọn thư mục khác").clicked() {
                            self.duong_dan.clear();
                            self.trang_thai = TrangThai::Cho;
                            self.xem_cu = None;
                        }
                        if gd::nut_rong(ui, "Chọn", KieuNut::Vien, !dang_chay, rong_chon).on_hover_text("Chọn thư mục").clicked() {
                            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                                self.duong_dan = p.display().to_string();
                            }
                        }
                        let co_duong_dan = !self.duong_dan.trim().is_empty();
                        if let TrangThai::DangChay { tien_do, .. } = &self.trang_thai {
                            // Đang quét: nút chính thành Hủy; bấm thì báo luồng quét dừng.
                            let dang_huy = tien_do.da_huy();
                            if gd::nut_rong(ui, if dang_huy { "Đang hủy…" } else { "Hủy" }, KieuNut::Huy, !dang_huy, rong_chinh).clicked() {
                                tien_do.huy.store(true, Ordering::Relaxed);
                            }
                        } else if (gd::nut_rong(ui, "Lấy link", KieuNut::Chinh, co_duong_dan, rong_chinh).clicked() || enter) && co_duong_dan {
                            self.bat_dau(ctx);
                        }
                    });
                });
                ui.add_space(12.0);

                match &self.trang_thai {
                    // Đã chọn thư mục nhưng chưa lấy link: khung Kết quả chờ.
                    TrangThai::Cho if !self.duong_dan.trim().is_empty() => {
                        gd::tam(ui, |ui| {
                            ui.label(egui::RichText::new("Kết quả").font(gd::dam(20.0)));
                            ui.label(egui::RichText::new("Bấm Lấy link để quét. File Excel lưu ra Desktop: link_<tên thư mục>.xlsx — cột A đường dẫn file PDF, cột B link xem trên Google Drive. Đã có file cùng tên thì thêm (2), (3)…, không ghi đè.").color(gd::CHU_PHU));
                        });
                    }
                    // Chưa chọn thư mục: 5 thư mục lấy link gần đây; bấm vào thì hỏi quét lại hay xem kết quả cũ.
                    TrangThai::Cho => {
                        let mut chon: Option<usize> = None;
                        gd::tam(ui, |ui| {
                            ui.label(egui::RichText::new("Gần đây").font(gd::dam(20.0)));
                            if self.gan_day.is_empty() {
                                ui.label(egui::RichText::new("Chưa lấy link thư mục nào. Thư mục đã lấy sẽ hiện ở đây để bấm lấy lại nhanh.").color(gd::CHU_PHU));
                            }
                            for (i, m) in self.gan_day.iter().enumerate() {
                                if muc_gan_day(ui, m).clicked() {
                                    chon = Some(i);
                                }
                            }
                        });
                        if chon.is_some() {
                            self.hoi = chon;
                        }
                    }
                    TrangThai::DangChay { tien_do, .. } => {
                        let (tim, doc) = (tien_do.da_tim.load(Ordering::Relaxed), tien_do.da_doc.load(Ordering::Relaxed));
                        gd::tam(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                let t = if doc == 0 { format!("Đang tìm file PDF… {}", so(tim)) } else { format!("Đang đọc link {} / {}", so(doc), so(tim)) };
                                ui.label(egui::RichText::new(t).font(gd::dam(17.0)));
                            });
                            gd::thanh_tien_do(ui, if doc == 0 { 0.0 } else { doc as f32 / tim.max(1) as f32 });
                        });
                    }
                    TrangThai::DaHuy => {
                        gd::tam(ui, |ui| {
                            gd::chip(ui, "Đã hủy", gd::CHU_VUA, gd::VIEN_NHAT);
                            ui.label(egui::RichText::new("Đã dừng quét, không tạo file Excel. Bấm Lấy link để quét lại từ đầu.").color(gd::CHU_PHU));
                        });
                    }
                    TrangThai::Loi(e) => {
                        gd::tam(ui, |ui| {
                            gd::chip(ui, "Lỗi", gd::DO, gd::DO_NEN);
                            ui.label(egui::RichText::new(e).color(gd::DO));
                        });
                    }
                    TrangThai::Xong(b) => {
                        gd::tam(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("Kết quả").font(gd::dam(20.0)));
                                if b.co_link == b.tong {
                                    gd::chip(ui, "Đủ link", gd::XANH_LA, gd::XANH_LA_NEN);
                                } else if b.co_link == 0 {
                                    gd::chip(ui, "Không có link nào", gd::DO, gd::DO_NEN);
                                } else {
                                    gd::chip(ui, "Thiếu link", gd::CAM, gd::CAM_NEN);
                                }
                                if self.xem_cu.is_some() {
                                    gd::chip(ui, "Kết quả cũ", gd::CHU_VUA, gd::VIEN_NHAT);
                                }
                            });
                            if let Some(luc) = &self.xem_cu {
                                ui.label(egui::RichText::new(format!("Kết quả lần lấy lúc {luc}, chưa quét lại — file mới đẩy lên sau đó chưa có. Bấm Lấy link để quét lại từ đầu.")).color(gd::CAM));
                            }
                            ui.add_space(4.0);
                            let rong = (ui.available_width() - 3.0 * 8.0) / 4.0;
                            ui.horizontal(|ui| {
                                gd::o_so(ui, rong, &so(b.tong), "File PDF", gd::CHU);
                                gd::o_so(ui, rong, &so(b.co_link), "Có link", gd::XANH_LA);
                                gd::o_so(ui, rong, &so(b.khong_link.len()), "Chưa có link", if b.khong_link.is_empty() { gd::CHU_PHU } else { gd::CAM });
                                gd::o_so(ui, rong, &so(b.trung_ten.len()), "Tên dạng \"(1)\"", if b.trung_ten.is_empty() { gd::CHU_PHU } else { gd::CAM });
                            });
                            ui.add_space(4.0);
                            {
                                // Nhãn cột trái rộng cố định; giá trị dài (đường dẫn) xuống dòng trong phần còn lại.
                                let mut dong = |k: &str, v: String| {
                                    ui.horizontal_top(|ui| {
                                        ui.allocate_ui_with_layout(egui::vec2(110.0, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                                            ui.set_width(110.0);
                                            ui.label(egui::RichText::new(k).color(gd::CHU_PHU));
                                        });
                                        ui.add(egui::Label::new(v).wrap_mode(egui::TextWrapMode::Wrap));
                                    });
                                };
                                dong("Ổ Drive", b.o.clone());
                                dong("Thư mục", b.goc.display().to_string());
                                dong("Thư mục con", so(b.so_thu_muc));
                                dong("Dung lượng", format!("{:.2} GB", b.dung_luong as f64 / 1e9));
                                dong("Thời gian", format!("{:.1} giây", b.giay));
                                let sheet = if b.so_sheet > 1 { format!("  ({} sheet, mỗi sheet 65.000 dòng)", b.so_sheet) } else { String::new() };
                                dong("File Excel", format!("{}{sheet}", b.file_ra.display()));
                            }
                            if b.co_link == 0 {
                                ui.label(egui::RichText::new("Không đọc được link nào: thư mục có nằm trong ổ Google Drive không, và Google Drive có đang chạy không?").color(gd::DO));
                            }
                            ui.add_space(4.0);
                            ui.horizontal(|ui| {
                                if gd::nut(ui, "Mở file Excel", KieuNut::Chinh, b.file_ra.exists()).on_disabled_hover_text("File Excel đã bị xoá hoặc chuyển đi").clicked() {
                                    mo(&b.file_ra);
                                }
                                if gd::nut(ui, "Mở thư mục chứa", KieuNut::Vien, true).clicked() {
                                    mo(b.file_ra.parent().unwrap_or(Path::new(".")));
                                }
                            });
                            danh_sach(ui, "File chưa có link (chưa tải lên xong hoặc không thuộc Drive)", &b.khong_link);
                            danh_sach(ui, "File tên dạng \"(1)\", có thể là bản trùng", &b.trung_ten);
                            danh_sach(ui, "Không đọc được", &b.loi_doc);
                        });
                    }
                }
            });
        });
    }
}
