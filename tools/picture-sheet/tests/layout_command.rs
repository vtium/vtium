//! `picture-sheet --layout-rules` on a tree that declares no screen: the
//! command says so and fails, since a check that read nothing proves
//! nothing.

use std::path::Path;
use std::process::Command;

#[test]
fn a_tree_with_no_screen_fails_the_layout_check() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-screen");
    std::fs::create_dir_all(&root).expect("the folder is made");
    std::fs::write(root.join("baseline-stores.conf"), "# no store\n").expect("written");
    // the program asks git which files the tree holds
    let git = Command::new("git")
        .args(["init", "-q"])
        .current_dir(&root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .status()
        .expect("git runs");
    assert!(git.success());
    let out = Command::new(env!("CARGO_BIN_EXE_picture-sheet"))
        .arg("--layout-rules")
        .arg("--root")
        .arg(&root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .output()
        .expect("picture-sheet runs");
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&out.stderr),
        format!(
            "picture-sheet: {} declares no text baseline of a screen\n",
            root.display()
        )
    );
}
