use std::{env, path::PathBuf, process::Command};
fn main() {
    for name in [
        "app/Flow.ico",
        "app/English.ico",
        "app/Traditional.ico",
        "app/Simplified.ico",
        "native/Flow.rc",
    ] {
        println!("cargo:rerun-if-changed={name}");
    }
    let target = env::var("TARGET").unwrap();
    let arch = target.split('-').next().unwrap();
    let folder = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let (out, res) = if target.ends_with("-msvc") {
        let out = folder.join("Flow.res");
        let res = Command::new("rc.exe")
            .args(["/nologo", "/fo"])
            .arg(&out)
            .arg("native/Flow.rc")
            .status()
            .expect("Run from a Visual Studio developer prompt with rc.exe");
        (out, res)
    } else {
        let out = folder.join("Flow.res.o");
        let tool = format!("{arch}-w64-mingw32-windres");
        let res = Command::new(&tool)
            .args(["-i", "native/Flow.rc", "-O", "coff", "-o"])
            .arg(&out)
            .status()
            .expect("LLVM-MinGW windres required");
        (out, res)
    };
    assert!(res.success(), "Resource compilation failed");
    println!("cargo:rustc-link-arg-cdylib={}", out.display());
}
