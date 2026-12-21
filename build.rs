//! Windows: nhúng icon vào file .exe (Explorer, thanh tác vụ). Nền tảng khác không làm gì.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon/icon.ico");
        res.compile().expect("không nhúng được icon Windows");
    }
}
