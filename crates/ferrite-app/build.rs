#[cfg(windows)]
fn main() {
    use std::{env, path::PathBuf, process::Command};
    generate_icon_table();
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let rc = out.join("forge.rc");
    let res = out.join("forge.res");
    let icon = manifest.join("assets/icon.ico");
    std::fs::copy(&icon, out.join("icon.ico")).expect("copy icon");
    std::fs::write(&rc, "1 ICON \"icon.ico\"\n").expect("write icon resource");
    let kit = PathBuf::from(r"C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\rc.exe");
    let status = Command::new(kit).current_dir(&out).arg("/nologo").arg(format!("/fo{}", res.display())).arg(&rc).status().expect("Windows resource compiler");
    assert!(status.success(), "Windows icon resource failed");
    println!("cargo:rustc-link-arg={}", res.display());
    println!("cargo:rerun-if-changed={}", icon.display());
}

#[cfg(not(windows))]
fn main() { generate_icon_table(); }

fn generate_icon_table() {
    use std::{fmt::Write, path::PathBuf};
    let dir = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("manifest")).join("assets/icons");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut names: Vec<_> = std::fs::read_dir(&dir).expect("icons").flatten()
        .filter_map(|e| e.file_name().to_str().map(str::to_owned))
        .filter(|n| n.ends_with(".svg")).collect();
    names.sort();
    let mut table = String::from("pub static ICONS: &[(&str, &[u8])] = &[\n");
    for name in names {
        let key = name.trim_end_matches(".svg");
        let path = dir.join(&name);
        let _ = writeln!(table, "    ({key:?}, include_bytes!({:?})),", path.display().to_string());
    }
    table.push_str("];\n");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    std::fs::write(out.join("icons_table.rs"), table).expect("write icons table");
}
