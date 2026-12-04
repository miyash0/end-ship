fn main() {
    println!("cargo:rerun-if-changed=../../../assets/icons/end-gateway/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("../../../assets/icons/end-gateway/icon.ico")
            .compile()
            .expect("embed the Windows icon");
    }
}
