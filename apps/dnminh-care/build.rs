//! Gives the program its icon, version details and manifest.

use std::env::var;

fn main() {
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=build.rs");
    if var("CARGO_CFG_WINDOWS").is_err() {
        return;
    }
    let dir = var("CARGO_MANIFEST_DIR").unwrap().replace('\\', "/");
    let v = var("CARGO_PKG_VERSION").unwrap();
    let n = format!("{},0", v.replace('.', ","));
    let rc = format!(
        r#"#pragma code_page(65001)
1 ICON "{dir}/assets/icon.ico"
1 24 "{dir}/assets/app.manifest"
1 VERSIONINFO
FILEVERSION {n}
PRODUCTVERSION {n}
FILEFLAGSMASK 0x3F
FILEFLAGS 0
FILEOS 0x40004
FILETYPE 1
FILESUBTYPE 0
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "DNMINH"
      VALUE "FileDescription", "DNMINH Care"
      VALUE "FileVersion", "{v}"
      VALUE "InternalName", "dnminh-care"
      VALUE "LegalCopyright", "DNMINH"
      VALUE "OriginalFilename", "dnminh-care.exe"
      VALUE "ProductName", "DNMINH Care"
      VALUE "ProductVersion", "{v}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x0409, 0x04B0
  END
END
"#
    );
    let file = std::path::Path::new(&var("OUT_DIR").unwrap()).join("app.rc");
    std::fs::write(&file, rc).unwrap();
    embed_resource::compile(&file, embed_resource::NONE).manifest_required().unwrap();
}
