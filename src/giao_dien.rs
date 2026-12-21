//! Kiểu Red Hat (theo sohoa-sm): bảng màu, phông Red Hat Text / Display nhúng trong app, nút viên thuốc,
//! tấm trắng bo 16, ô thả viền đứt, ô số liệu.

use eframe::egui::{self, Color32, FontData, FontFamily, FontId, Rect, Sense, Stroke, StrokeKind};
use std::sync::Arc;

const fn rgb(c: u32) -> Color32 {
    Color32::from_rgb((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

pub const NEN: Color32 = rgb(0xf0f0f0);
pub const CHU: Color32 = rgb(0x151515);
pub const CHU_VUA: Color32 = rgb(0x4d4d4d);
pub const CHU_PHU: Color32 = rgb(0x6a6e73);
pub const VIEN: Color32 = rgb(0xd2d2d2);
pub const VIEN_NHAT: Color32 = rgb(0xe0e0e0);
pub const VIEN_DUT: Color32 = rgb(0xb8bbbe);
pub const XAM_NEN: Color32 = rgb(0xfafafa);
pub const XANH: Color32 = rgb(0x0066cc);
pub const XANH_DAM: Color32 = rgb(0x004d99);
pub const XANH_NHAT: Color32 = rgb(0xe0f0ff);
pub const XANH_LA: Color32 = rgb(0x3e8635);
pub const XANH_LA_NEN: Color32 = rgb(0xf3faf2);
pub const DO: Color32 = rgb(0xc9190b);
pub const DO_NEN: Color32 = rgb(0xfce3e3);
pub const DO_RH: Color32 = rgb(0xee0000);
pub const CAM: Color32 = rgb(0xb26a00);
pub const CAM_NEN: Color32 = rgb(0xfdf7e7);
pub const DEN: Color32 = rgb(0x151515);
pub const BO_TAM: f32 = 16.0;

/// Red Hat Text thường.
pub fn chu(co: f32) -> FontId {
    FontId::new(co, FontFamily::Proportional)
}

/// Red Hat Text vừa (cỡ < 15) hoặc Red Hat Display vừa (cỡ ≥ 15, cho tiêu đề).
pub fn dam(co: f32) -> FontId {
    FontId::new(co, FontFamily::Name(if co >= 15.0 { "rh_display".into() } else { "rh_dam".into() }))
}

/// Cài phông: Red Hat trước; ký tự Red Hat không có (ơ, ư, nguyên âm có dấu thanh) lấy ở phông hệ thống.
pub fn cai_phong(ctx: &egui::Context) {
    let mut f = egui::FontDefinitions::default();
    for (ten, du_lieu) in [
        ("rh_text", &include_bytes!("../assets/fonts/RedHatText-Regular.ttf")[..]),
        ("rh_text_vua", &include_bytes!("../assets/fonts/RedHatText-Medium.ttf")[..]),
        ("rh_display_vua", &include_bytes!("../assets/fonts/RedHatDisplay-Medium.ttf")[..]),
    ] {
        f.font_data.insert(ten.into(), Arc::new(FontData::from_static(du_lieu)));
    }
    let doc = |ds: &[&str]| ds.iter().find_map(|p| std::fs::read(p).ok());
    let thuong = doc(&[r"C:\Windows\Fonts\segoeui.ttf", r"C:\Windows\Fonts\arial.ttf", "/System/Library/Fonts/Supplemental/Arial.ttf"]);
    let dam_he_thong = doc(&[r"C:\Windows\Fonts\segoeuisb.ttf", r"C:\Windows\Fonts\arialbd.ttf", "/System/Library/Fonts/Supplemental/Arial Bold.ttf"]);
    let mut du_phong = |ten: &str, du_lieu: Option<Vec<u8>>| {
        du_lieu.map(|d| {
            f.font_data.insert(ten.into(), Arc::new(FontData::from_owned(d)));
            ten.to_string()
        })
    };
    let ht = du_phong("he_thong", thuong);
    let ht_dam = du_phong("he_thong_dam", dam_he_thong).or_else(|| ht.clone());
    let ho = |dau: &str, phu: &Option<String>| {
        let mut v = vec![dau.to_string()];
        v.extend(phu.clone());
        v
    };
    f.families.get_mut(&FontFamily::Proportional).unwrap().splice(0..0, ho("rh_text", &ht));
    f.families.insert(FontFamily::Name("rh_dam".into()), ho("rh_text_vua", &ht_dam));
    f.families.insert(FontFamily::Name("rh_display".into()), ho("rh_display_vua", &ht_dam));
    ctx.set_fonts(f);

    ctx.global_style_mut(|s| {
        s.visuals = egui::Visuals::light();
        s.visuals.panel_fill = NEN;
        s.visuals.window_fill = Color32::WHITE;
        s.visuals.override_text_color = Some(CHU);
        s.visuals.selection.bg_fill = XANH_NHAT;
        s.visuals.selection.stroke = Stroke::new(1.0, CHU);
        s.visuals.extreme_bg_color = Color32::WHITE;
        s.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, VIEN);
        s.visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, XANH);
        s.visuals.widgets.active.bg_stroke = Stroke::new(1.0, XANH);
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.text_styles.insert(egui::TextStyle::Body, chu(14.0));
        s.text_styles.insert(egui::TextStyle::Button, dam(13.0));
    });
}

/// Trộn `a` (tỉ lệ `t`) với `b`.
pub fn tron(a: Color32, b: Color32, t: f32) -> Color32 {
    let k = |x: u8, y: u8| (x as f32 * t + y as f32 * (1.0 - t)).round() as u8;
    Color32::from_rgb(k(a.r(), b.r()), k(a.g(), b.g()), k(a.b(), b.b()))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum KieuNut {
    /// Nền xanh chữ trắng (hành động chính).
    Chinh,
    /// Viền xám chữ đen; rê chuột viền và chữ chuyển xanh.
    Vien,
}

/// Nút viên thuốc cao 36, đệm ngang 18, chữ Red Hat Text vừa 13. `bat = false`: mờ, không bấm được.
pub fn nut(ui: &mut egui::Ui, nhan: &str, kieu: KieuNut, bat: bool) -> egui::Response {
    let f = dam(13.0);
    let g = ui.painter().layout_no_wrap(nhan.into(), f.clone(), CHU);
    let (r, ph) = ui.allocate_exact_size(egui::vec2(g.size().x + 36.0, 36.0), if bat { Sense::click() } else { Sense::hover() });
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, bat, nhan));
    let re = bat && ph.hovered();
    let (nen, vien, mau) = match (kieu, re) {
        (KieuNut::Chinh, false) => (XANH, XANH, Color32::WHITE),
        (KieuNut::Chinh, true) => (XANH_DAM, XANH_DAM, Color32::WHITE),
        (KieuNut::Vien, false) => (Color32::WHITE, VIEN, CHU),
        (KieuNut::Vien, true) => (Color32::WHITE, XANH, XANH),
    };
    let mo = |c: Color32| if bat { c } else { tron(c, Color32::WHITE, 0.45) };
    let p = ui.painter();
    p.rect(r, r.height() / 2.0, mo(nen), Stroke::new(1.0, mo(vien)), StrokeKind::Inside);
    p.text(r.center(), egui::Align2::CENTER_CENTER, nhan, f, mo(mau));
    if ph.has_focus() {
        p.rect_stroke(r.expand(2.0), r.height() / 2.0 + 2.0, Stroke::new(2.0, XANH), StrokeKind::Outside);
    }
    if bat { ph.on_hover_cursor(egui::CursorIcon::PointingHand) } else { ph }
}

/// Tấm trắng bo 16, đệm 24.
pub fn tam<R>(ui: &mut egui::Ui, noi_dung: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(Color32::WHITE)
        .corner_radius(BO_TAM)
        .inner_margin(24)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            noi_dung(ui)
        })
        .inner
}

/// Đường viền đứt bo góc `bo` quanh `r`.
pub fn vien_dut(p: &egui::Painter, r: Rect, bo: f32, net: Stroke) {
    let mut diem: Vec<egui::Pos2> = Vec::with_capacity(4 * 9 + 1);
    let goc = [(r.right() - bo, r.top() + bo, -90.0_f32), (r.right() - bo, r.bottom() - bo, 0.0), (r.left() + bo, r.bottom() - bo, 90.0), (r.left() + bo, r.top() + bo, 180.0)];
    for (cx, cy, bat_dau) in goc {
        for i in 0..=8 {
            let a = (bat_dau + 90.0 * i as f32 / 8.0).to_radians();
            diem.push(egui::pos2(cx + bo * a.cos(), cy + bo * a.sin()));
        }
    }
    diem.push(diem[0]);
    p.extend(egui::Shape::dashed_line(&diem, net, 6.0, 4.0));
}

/// Ô thả thư mục cao `cao`: viền đứt xám, khi đang kéo file qua thì nền và viền xanh. Trả về phản hồi bấm.
pub fn o_tha(ui: &mut egui::Ui, cao: f32, dang_keo: bool, bat: bool) -> egui::Response {
    let (r, ph) = ui.allocate_exact_size(egui::vec2(ui.available_width(), cao), if bat { Sense::click() } else { Sense::hover() });
    let sang = dang_keo || (bat && ph.hovered());
    let p = ui.painter();
    p.rect_filled(r, 12.0, if sang { XANH_NHAT } else { XAM_NEN });
    vien_dut(p, r.shrink(1.0), 12.0, Stroke::new(1.5, if sang { XANH } else { VIEN_DUT }));
    let c = r.center();
    // Hình thư mục đơn giản
    let tm = Rect::from_center_size(c - egui::vec2(0.0, 30.0), egui::vec2(40.0, 30.0));
    let mau_tm = if sang { XANH } else { CHU_PHU };
    p.rect_stroke(tm, 4.0, Stroke::new(1.8, mau_tm), StrokeKind::Middle);
    p.line_segment([tm.left_top() + egui::vec2(0.0, 7.0), tm.right_top() + egui::vec2(0.0, 7.0)], Stroke::new(1.8, mau_tm));
    let tieu_de = if dang_keo { "Thả thư mục vào đây" } else { "Kéo thả thư mục Google Drive vào đây" };
    p.text(c + egui::vec2(0.0, 12.0), egui::Align2::CENTER_CENTER, tieu_de, dam(17.0), if sang { XANH_DAM } else { CHU });
    p.text(c + egui::vec2(0.0, 36.0), egui::Align2::CENTER_CENTER, "hoặc bấm vào đây để chọn thư mục, hoặc dán đường dẫn bên dưới", chu(13.0), CHU_PHU);
    if bat { ph.on_hover_cursor(egui::CursorIcon::PointingHand) } else { ph }
}

/// Ô số liệu: số lớn (Display 24, màu `mau`) và nhãn xám bên dưới, trên nền xám bo 12.
pub fn o_so(ui: &mut egui::Ui, rong: f32, so: &str, nhan: &str, mau: Color32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(rong, 74.0), Sense::hover());
    let p = ui.painter();
    p.rect(r, 12.0, XAM_NEN, Stroke::new(1.0, VIEN_NHAT), StrokeKind::Inside);
    p.text(r.left_top() + egui::vec2(16.0, 14.0), egui::Align2::LEFT_TOP, so, dam(24.0), mau);
    p.text(r.left_bottom() + egui::vec2(16.0, -14.0), egui::Align2::LEFT_BOTTOM, nhan, chu(12.5), CHU_PHU);
}

/// Nhãn viên (chip) màu `mau` trên nền `nen`.
pub fn chip(ui: &mut egui::Ui, chu_nhan: &str, mau: Color32, nen: Color32) {
    let g = ui.painter().layout_no_wrap(chu_nhan.into(), dam(12.5), mau);
    let (r, _) = ui.allocate_exact_size(g.size() + egui::vec2(24.0, 10.0), Sense::hover());
    ui.painter().rect_filled(r, r.height() / 2.0, nen);
    ui.painter().galley(r.center() - g.size() / 2.0, g, mau);
}

/// Thanh tiến độ mảnh 6 px.
pub fn thanh_tien_do(ui: &mut egui::Ui, t: f32) {
    let (r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 6.0), Sense::hover());
    ui.painter().rect_filled(r, 3.0, VIEN_NHAT);
    let mut d = r;
    d.set_width(r.width() * t.clamp(0.0, 1.0));
    ui.painter().rect_filled(d, 3.0, XANH);
}

/// Thanh đầu trang đen, gạch đỏ Red Hat bên dưới, tiêu đề trắng.
pub fn thanh_dau(ui: &mut egui::Ui, tieu_de: &str, phu: &str) {
    egui::Panel::top("thanh_dau").exact_size(56.0).show_separator_line(false).frame(egui::Frame::new().fill(DEN)).show(ui, |ui| {
        let r = ui.max_rect();
        let p = ui.painter();
        p.rect_filled(Rect::from_min_size(r.left_bottom() - egui::vec2(0.0, 3.0), egui::vec2(r.width(), 3.0)), 0.0, DO_RH);
        let o = Rect::from_center_size(egui::pos2(r.left() + 36.0, r.center().y - 1.5), egui::vec2(22.0, 22.0));
        p.rect_filled(o, 5.0, DO_RH);
        p.text(o.center(), egui::Align2::CENTER_CENTER, "L", dam(15.0), Color32::WHITE);
        p.text(egui::pos2(r.left() + 58.0, r.center().y - 1.5), egui::Align2::LEFT_CENTER, tieu_de, dam(17.0), Color32::WHITE);
        p.text(egui::pos2(r.right() - 24.0, r.center().y - 1.5), egui::Align2::RIGHT_CENTER, phu, chu(12.5), rgb(0xb8bbbe));
    });
}

/// Nút tròn 36 có dấu ✕ (vẽ bằng hai nét, không phụ thuộc phông): viền xám, rê chuột viền và nét đỏ.
pub fn nut_dong(ui: &mut egui::Ui, tip: &str) -> egui::Response {
    let (r, ph) = ui.allocate_exact_size(egui::vec2(36.0, 36.0), Sense::click());
    ph.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    let re = ph.hovered();
    let p = ui.painter();
    p.circle(r.center(), 17.5, if re { DO_NEN } else { Color32::WHITE }, Stroke::new(1.0, if re { DO } else { VIEN }));
    let (c, d) = (r.center(), 5.5);
    let net = Stroke::new(1.8, if re { DO } else { CHU_VUA });
    p.line_segment([c + egui::vec2(-d, -d), c + egui::vec2(d, d)], net);
    p.line_segment([c + egui::vec2(-d, d), c + egui::vec2(d, -d)], net);
    ph.on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand)
}
