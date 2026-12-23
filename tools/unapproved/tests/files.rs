//! The list's reads and writes of a file on disk.

use std::path::Path;

use vtium_unapproved::{FILE, List};

#[test]
fn a_missing_file_is_an_error_to_read_and_empty_to_read_or_empty() {
    let gone = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-such-dir/unapproved.tsv");
    let e = List::read(&gone).map(|l| l.text()).unwrap_err();
    assert!(
        e.to_string().starts_with(&gone.display().to_string()),
        "{e}"
    );
    let empty = List::read_or_empty(&gone).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(empty.rows(), []);
    assert_eq!(empty.text(), "");
}

#[test]
fn a_list_writes_its_text_to_its_file() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("unapproved-write");
    std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    let path = dir.join(FILE);
    std::fs::write(&path, "# head\na\tone\n").unwrap_or_else(|e| panic!("{e}"));
    let mut list = List::read(&path).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(list.add("b", "two"), Ok(true));
    list.write().unwrap_or_else(|e| panic!("{e}"));
    let read = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(read, "# head\na\tone\nb\ttwo\n");
}
