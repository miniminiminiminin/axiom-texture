//! Puts the genomes of genes/ into the program and, on Windows, compiles the shaders with DXC out of the Windows SDK (or the one `DXC` names).
use std::{env, fmt::Write, fs, path::{Path, PathBuf}, process::Command};

/// The passes of cell.hlsl and automaton.hlsl this crate runs; src/grower.rs has them in the same order.
const PASSES: [&str; 9] = ["born", "express", "shrink", "flood", "ripen", "plant", "turn", "dry", "number"];

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=genes");
    println!("cargo:rerun-if-changed=src/shaders");
    println!("cargo:rerun-if-env-changed=DXC");
    library(&out);
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") { shaders(&out) }
}

fn library(out: &Path) {
    let mut files: Vec<PathBuf> = fs::read_dir("genes").expect("the folder genes").flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "gene")).collect();
    files.sort();
    let mut text = String::from("const LIBRARY: &[(&str, &str)] = &[\n");
    for f in &files {
        let full = fs::canonicalize(f).unwrap();
        writeln!(text, "    ({:?}, include_str!({:?})),", f.file_stem().unwrap().to_str().unwrap(), full.to_str().unwrap()).unwrap();
    }
    fs::write(out.join("library.rs"), text + "];\n").unwrap();
}

fn shaders(out: &Path) {
    let dxc = dxc();
    std::thread::scope(|s| {
        for pass in PASSES {
            let dxc = &dxc;
            s.spawn(move || {
                let made = Command::new(dxc).args(["-T", "cs_6_6", "-O3", "-HV", "2021", "-Wno-logical-op-parentheses", "-E", pass, "-Fo"]).arg(out.join(format!("{pass}.dxil"))).arg("src/shaders/cell.hlsl").output();
                let made = made.unwrap_or_else(|e| panic!("{} did not start: {e}", dxc.display()));
                assert!(made.status.success(), "{pass}: {}", String::from_utf8_lossy(&made.stderr));
            });
        }
    });
}

fn dxc() -> PathBuf {
    if let Some(p) = env::var_os("DXC") { return p.into() }
    let kits = env::var_os("ProgramFiles(x86)").map(|p| PathBuf::from(p).join("Windows Kits/10/bin")).unwrap_or_default();
    // By the numbers of a version, not by its letters: 10.0.9 comes before 10.0.26100.
    let version = |p: &PathBuf| p.file_name().unwrap().to_string_lossy().split('.').map(|n| n.parse().unwrap_or(0)).collect::<Vec<u32>>();
    let mut found: Vec<PathBuf> = fs::read_dir(&kits).into_iter().flatten().flatten().map(|d| d.path()).filter(|d| d.join("x64/dxc.exe").is_file()).collect();
    found.sort_by_key(version);
    found.pop().map(|d| d.join("x64/dxc.exe")).unwrap_or_else(|| panic!("no dxc.exe in {}: install the Windows SDK 10.0.22621 or newer, or set DXC to one from https://github.com/microsoft/DirectXShaderCompiler/releases", kits.display()))
}
