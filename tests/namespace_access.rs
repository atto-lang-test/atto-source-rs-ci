//! Files of one namespace use each other's top-level names, through the real
//! `attoc`. The cases are in namespace-access.mjs, which also runs the guests.
use std::process::Command;

#[test]
fn files_of_a_namespace_share_their_names() {
    let out = Command::new("node").current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["tests/namespace-access.mjs", env!("CARGO_BIN_EXE_attoc")]).output().expect("node");
    let text = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(out.status.success(), "{text}");
    print!("{text}");
}
