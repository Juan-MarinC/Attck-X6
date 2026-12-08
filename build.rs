// Ícono y datos del .exe en Windows
fn main() {
    println!("cargo:rerun-if-changed=assets/x6.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/x6.ico").set("ProductName", "X6 Control").set("FileDescription", "X6 Control");
        res.compile().expect("no se pudo incrustar el ícono");
    }
}
