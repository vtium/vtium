//! Compiles the test cases that `cases/cases.list` names into the library,
//! in the list's order, so a binary built from it carries them and reads no
//! file at run time. A name the list holds with no file under `cases/`
//! stops the build where `include_str!` looks for it.

use std::path::Path;

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("cases");
    println!("cargo::rerun-if-changed={}", dir.display());
    let list = std::fs::read_to_string(dir.join("cases.list")).expect("cases/cases.list");
    let mut out = String::from("&[\n");
    for id in list
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        out.push_str(&format!(
            "    ({id:?}, include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/cases/{id}.testcase\"))),\n"
        ));
    }
    out.push(']');
    let path = Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("cases.rs");
    std::fs::write(path, out).expect("OUT_DIR/cases.rs");
}
