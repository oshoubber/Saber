use std::{env, fs, path::PathBuf, process::Command};

mod art;
fn main() {
    println!("cargo:rerun-if-changed=art.rs");
    let icon = art::generate();

    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let source = out.join("snipma.rc");
    let res = out.join("snipma.res");
    let version = env!("CARGO_PKG_VERSION");
    let numeric = format!(
        "{},{},{},0",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH"),
    );
    fs::write(
        &source,
        format!(
            r#"1 ICON "{}"
1 VERSIONINFO
FILEVERSION {numeric}
PRODUCTVERSION {numeric}
FILEOS 0x40004
FILETYPE 1
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "FileDescription", "Snipma"
            VALUE "FileVersion", "{version}"
            VALUE "OriginalFilename", "Snipma.exe"
            VALUE "ProductName", "Snipma"
            VALUE "ProductVersion", "{version}"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#,
            icon.to_string_lossy().replace('\\', "/")
        ),
    )
    .unwrap();
    let kits = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join("Windows Kits/10/bin");
    let mut candidates: Vec<_> = fs::read_dir(kits)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path().join("x64/rc.exe"))
        .filter(|p| p.is_file())
        .collect();
    candidates.sort();
    let rc = candidates.pop().unwrap_or_else(|| "rc.exe".into());
    assert!(
        Command::new(rc)
            .arg("/nologo")
            .arg("/fo")
            .arg(&res)
            .arg(source)
            .status()
            .expect("Windows SDK resource compiler is required to embed Snipma's icon")
            .success()
    );
    println!("cargo:rustc-link-arg-bins={}", res.display());
}
