//! What a run moved: the files of the working tree that git sees as
//! changed or new, each with a hash of its bytes, taken before the run and
//! again after it. A file whose state differs between the two moved.
//! Only these files are read, so a clean tree costs nothing to take.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hasher};
use std::path::Path;
use std::process::Command;

/// The state of the working tree: each file that differs from what git
/// holds or is new, by its path from the top of the tree, with a hash of
/// its bytes, or none when it is gone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tree(BTreeMap<String, Option<u64>>);

impl Tree {
    /// Takes the state of the working tree at `root`.
    pub fn take(root: &Path) -> Result<Tree, String> {
        let out = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(["status", "--porcelain=v1", "-z", "-uall", "--no-renames"])
            .output()
            .map_err(|e| format!("cannot run git status: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "git status failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        let text = String::from_utf8(out.stdout)
            .map_err(|_| "git status names a path that is not UTF-8".to_owned())?;
        let mut files = BTreeMap::new();
        for entry in text.split('\0').filter(|e| e.len() > 3) {
            let path = &entry[3..];
            files.insert(path.to_owned(), hash(&root.join(path)));
        }
        Ok(Tree(files))
    }

    /// The paths whose state differs between `self`, taken before a run,
    /// and `after`: a file changed, new or gone, or put back as git holds
    /// it.
    pub fn moved(&self, after: &Tree) -> Vec<String> {
        let mut paths: Vec<&String> = self.0.keys().chain(after.0.keys()).collect();
        paths.sort();
        paths.dedup();
        paths
            .into_iter()
            .filter(|p| self.0.get(*p) != after.0.get(*p))
            .cloned()
            .collect()
    }

    /// Whether the file at `path` differs from what git holds, or is new.
    pub fn differs(&self, path: &str) -> bool {
        matches!(self.0.get(path), Some(Some(_)))
    }
}

/// A hash of the file's bytes, or none when it cannot be read.
fn hash(path: &Path) -> Option<u64> {
    let bytes = std::fs::read(path).ok()?;
    let mut h = DefaultHasher::new();
    h.write(&bytes);
    Some(h.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(files: &[(&str, Option<u64>)]) -> Tree {
        Tree(files.iter().map(|(p, h)| ((*p).to_owned(), *h)).collect())
    }

    #[test]
    fn a_file_moved_when_its_bytes_or_its_state_differ() {
        let before = tree(&[
            ("same", Some(1)),
            ("rewritten", Some(2)),
            ("put-back", Some(3)),
            ("deleted", Some(4)),
        ]);
        let after = tree(&[
            ("same", Some(1)),
            ("rewritten", Some(5)),
            ("deleted", None),
            ("new", Some(6)),
        ]);
        assert_eq!(
            before.moved(&after),
            ["deleted", "new", "put-back", "rewritten"]
        );
        assert_eq!(before.moved(&before), Vec::<String>::new());
        assert!(after.differs("rewritten") && after.differs("new"));
        assert!(!after.differs("put-back") && !after.differs("deleted"));
    }

    #[test]
    fn the_tree_hashes_each_changed_or_new_file_that_git_sees() {
        let root = std::env::temp_dir().join(format!("vtium-bless-moved-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("the folder is made");
        let git = |args: &[&str]| {
            let out = Command::new("git")
                .arg("-C")
                .arg(&root)
                .args(["-c", "user.name=t", "-c", "user.email=t@t"])
                .args(args)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .output()
                .expect("git runs");
            assert!(out.status.success(), "git {args:?}");
        };
        git(&["init", "-q"]);
        std::fs::write(root.join("kept.txt"), "a\n").expect("written");
        git(&["add", "-A"]);
        git(&["commit", "-q", "-m", "a throwaway tree for the test"]);
        let clean = Tree::take(&root).expect("the tree reads");
        assert_eq!(clean, Tree::default());
        std::fs::write(root.join("kept.txt"), "b\n").expect("written");
        std::fs::create_dir_all(root.join("new")).expect("the folder is made");
        std::fs::write(root.join("new/one.txt"), "c\n").expect("written");
        let after = Tree::take(&root).expect("the tree reads");
        assert_eq!(clean.moved(&after), ["kept.txt", "new/one.txt"]);
        std::fs::write(root.join("kept.txt"), "a\n").expect("written");
        assert_eq!(
            after.moved(&Tree::take(&root).expect("the tree reads")),
            ["kept.txt"],
            "a file put back as git holds it moved too"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
