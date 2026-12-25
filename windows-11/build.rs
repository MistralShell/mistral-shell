use std::process::Command;
/// Puts the icon and version info into the exe. The tools come from llvm-mingw, see README.md.
fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc"); println!("cargo:rerun-if-changed=assets/dock.ico"); println!("cargo:rerun-if-env-changed=LLVM_MINGW"); println!("cargo:rerun-if-env-changed=MISTRAL_REPO");
    let out = format!("{}/app.res.o", std::env::var("OUT_DIR").unwrap());
    let kit = std::env::var("LLVM_MINGW").expect("set LLVM_MINGW to the llvm-mingw folder, or build with build.ps1");
    let w = format!("{kit}/bin/x86_64-w64-mingw32-windres.exe");
    assert!(Command::new(&w).current_dir("assets").args(["app.rc", "-O", "coff", "-o", &out]).status().unwrap_or_else(|e| panic!("{w}: {e}")).success()); println!("cargo:rustc-link-arg-bins={out}");
}
