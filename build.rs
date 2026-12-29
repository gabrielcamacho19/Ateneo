use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/ateneo.rc");
    println!("cargo:rerun-if-changed=static/icons/ateneo.ico");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
    let res_obj = out_dir.join("ateneo_res.o");

    let windres = if Command::new("x86_64-w64-mingw32-windres")
        .arg("--version")
        .output()
        .is_ok()
    {
        "x86_64-w64-mingw32-windres"
    } else if Command::new("windres").arg("--version").output().is_ok() {
        "windres"
    } else {
        println!("cargo:warning=windres no encontrado; omitiendo ícono embebido en Windows");
        return;
    };

    let status = Command::new(windres)
        .args(["assets/ateneo.rc", "-O", "coff", "-o"])
        .arg(&res_obj)
        .status()
        .expect("Fallo ejecutando windres");

    if status.success() {
        println!("cargo:rustc-link-arg={}", res_obj.display());
    } else {
        println!("cargo:warning=windres terminó con error; compilando sin recurso de ícono");
    }
}
