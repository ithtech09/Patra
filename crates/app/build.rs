//! Menanam logo, informasi versi, dan manifest ke patra.exe (hanya target Windows).
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=patra.manifest");
    println!("cargo:rerun-if-changed=../../assets/icons/patra-icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows")
        && let Err(error) = embed()
    {
        println!("cargo:warning=sumber daya Windows tidak tertanam: {error}");
    }
}

fn embed() -> Result<(), Box<dyn std::error::Error>> {
    let here = std::env::var("CARGO_MANIFEST_DIR")?.replace('\\', "/");
    let version = std::env::var("CARGO_PKG_VERSION")?;
    let commas = format!("{},0", version.split('-').next().unwrap_or("0.0.0").replace('.', ","));
    let script = format!(
        r#"1 ICON "{here}/../../assets/icons/patra-icon.ico"
1 24 "{here}/patra.manifest"
1 VERSIONINFO
FILEVERSION {commas}
PRODUCTVERSION {commas}
FILEOS 0x40004L
FILETYPE 0x1L
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "Patra Team"
      VALUE "FileDescription", "Patra Code Editor"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "patra"
      VALUE "LegalCopyright", "Copyright (c) 2026 Patra Team. MIT License."
      VALUE "OriginalFilename", "patra.exe"
      VALUE "ProductName", "Patra Code Editor"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 1200
  END
END
"#
    );
    let path = std::path::Path::new(&std::env::var("OUT_DIR")?).join("patra.rc");
    std::fs::write(&path, script)?;
    embed_resource::compile(&path, embed_resource::NONE).manifest_optional()?;
    Ok(())
}
