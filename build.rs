
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winres::WindowsResource::new();

        res.set_icon("assets/vcomp.ico");
        res.set("ProductName", "V-COMP");
        res.set("FileDescription", "Video Compressor");

        res.compile()
            .expect("Impossible d'intégrer l'icône Windows");
    }
}
