//! Menanam logo ke patra.exe (hanya untuk target Windows).
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows")
        && let Err(error) = embed_resource::compile("patra.rc", embed_resource::NONE).manifest_optional()
    {
        println!("cargo:warning=logo tidak tertanam: {error}");
    }
}
