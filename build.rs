use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/moread.rc");
    println!("cargo:rerun-if-changed=assets/color-picker.cur");
    println!("cargo:rerun-if-changed=assets/moread.ico");
    println!("cargo:rerun-if-changed=assets/moread.manifest");
    if !env::var("TARGET")
        .unwrap_or_default()
        .contains("windows-gnu")
    {
        return;
    }

    let output = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("moread-res.o");
    let status = Command::new("windres")
        .args(["assets/moread.rc", "-O", "coff", "-o"])
        .arg(&output)
        .status()
        .expect("windres is required to embed Windows resources");
    assert!(status.success(), "windres failed");
    println!("cargo:rustc-link-arg={}", output.display());
}
