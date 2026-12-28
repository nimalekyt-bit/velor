use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=../velor-core/velor.rc");
    println!("cargo:rerun-if-changed=../../assets/branding/velor.ico");

    if !cfg!(windows) {
        return;
    }
    let ico = Path::new("../../assets/branding/velor.ico");
    if !ico.exists() {
        return;
    }
    let Some(rc_exe) = find_rc_exe() else {
        println!("cargo:warning=rc.exe not found; skipping velor.ico embedding");
        return;
    };
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let res_path = out_dir.join("velor.res");
    let (bin, title) = match env!("CARGO_PKG_NAME") {
        "velor-core" => ("velor", "Velor Desktop"),
        "velor-settings" => ("velor-settings", "Velor Settings"),
        "velor-watchdog" => ("velor-watchdog", "Velor Taskbar Recovery"),
        "velor-updater" => ("velor-updater", "Velor Updater"),
        _ => unreachable!(),
    };
    let version = format!(
        "{}.{}.{}.0",
        env!("CARGO_PKG_VERSION_MAJOR"),
        env!("CARGO_PKG_VERSION_MINOR"),
        env!("CARGO_PKG_VERSION_PATCH")
    );
    let resource = include_str!("velor.rc")
        .replace("@VERSION@", &version)
        .replace("@NUMERIC@", &version.replace('.', ","))
        .replace("@BIN@", bin)
        .replace("@TITLE@", title);
    let input = out_dir.join("velor.rc");
    std::fs::write(&input, resource).expect("write Windows version resource");
    let output = Command::new(&rc_exe)
        .args(["/nologo", "/fo"])
        .arg(&res_path)
        .arg(input)
        .output();
    match output {
        Ok(out) if out.status.success() => {
            println!("cargo:rustc-link-arg-bin={bin}={}", res_path.display());
        }
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr);
            let stdout = String::from_utf8_lossy(&out.stdout);
            panic!("rc.exe failed ({}): {stdout} {err}", out.status);
        }
        Err(e) => {
            println!("cargo:warning=failed to run rc.exe ({e}); skipping icon embedding");
        }
    }
}

fn find_rc_exe() -> Option<PathBuf> {
    if Command::new("rc.exe").arg("/?").output().is_ok() {
        return Some(PathBuf::from("rc.exe"));
    }
    let kits_bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let Ok(entries) = std::fs::read_dir(kits_bin) else {
        return None;
    };
    let mut candidates: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path().join("x64").join("rc.exe"))
        .filter(|p| p.is_file())
        .collect();
    candidates.sort();
    candidates.pop()
}
