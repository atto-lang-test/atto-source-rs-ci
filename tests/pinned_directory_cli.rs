#![cfg(target_os = "linux")]

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const INPUT: &str = "fnc answer() => int {\nreturn 42;\n}\n";
const EXPECTED: &str = "fnc answer() -> int {\n  return 42;\n}\n";

struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(label: &str) -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "oresfmt-dirfd-{label}-{}-{nonce}",
            std::process::id()
        ));
        fs::create_dir_all(&root).unwrap();
        let init = Command::new("git")
            .args(["init", "-q"])
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(init.status.success());
        Self { root }
    }

    fn run(&self, args: &[&str]) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_oresfmt"))
            .current_dir(&self.root)
            .args(args)
            .output()
            .unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn pinned_write_refuses_parent_traversal_without_touching_source() {
    let work = Scratch::new("traversal");
    fs::create_dir(work.root.join("sub")).unwrap();
    let source = work.root.join("sample.ores");
    fs::write(&source, INPUT).unwrap();

    let result = work.run(&[
        "--write",
        "--ok-to-mod-untracked-files",
        "sub/../sample.ores",
    ]);
    assert_eq!(result.status.code(), Some(2));
    assert_eq!(fs::read_to_string(&source).unwrap(), INPUT);
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("unsafe parent directory component"),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
}

#[test]
fn pinned_write_completes_and_leaves_no_staging_entries() {
    let work = Scratch::new("clean-staging");
    let directory = work.root.join("src");
    fs::create_dir(&directory).unwrap();
    let source = directory.join("sample.ores");
    fs::write(&source, INPUT).unwrap();

    let result = work.run(&["--write", "--ok-to-mod-untracked-files", "src/sample.ores"]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(fs::read_to_string(&source).unwrap(), EXPECTED);
    let entries: Vec<_> = fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0], "sample.ores");
}

#[test]
fn refused_traversal_leaves_the_rest_of_the_write_set_unchanged() {
    let work = Scratch::new("traversal-batch");
    fs::create_dir(work.root.join("sub")).unwrap();
    for name in ["a.ores", "z.ores"] {
        fs::write(work.root.join(name), INPUT).unwrap();
    }
    let result = work.run(&[
        "--write",
        "--ok-to-mod-untracked-files",
        "a.ores",
        "sub/../z.ores",
    ]);
    assert_eq!(result.status.code(), Some(2));
    for name in ["a.ores", "z.ores"] {
        assert_eq!(
            fs::read_to_string(work.root.join(name)).unwrap(),
            INPUT,
            "{name}"
        );
    }
}

#[test]
fn pinned_write_keeps_mode_and_refuses_a_symlinked_directory() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let work = Scratch::new("mode");
    fs::create_dir(work.root.join("real")).unwrap();
    let source = work.root.join("real/sample.ores");
    fs::write(&source, INPUT).unwrap();
    fs::set_permissions(&source, fs::Permissions::from_mode(0o640)).unwrap();
    symlink("real", work.root.join("link")).unwrap();

    let refused = work.run(&["--write", "--ok-to-mod-untracked-files", "link/sample.ores"]);
    assert_eq!(refused.status.code(), Some(2));
    assert_eq!(fs::read_to_string(&source).unwrap(), INPUT);

    let absolute = source.to_str().unwrap();
    let written = work.run(&["--write", "--ok-to-mod-untracked-files", absolute]);
    assert!(
        written.status.success(),
        "{}",
        String::from_utf8_lossy(&written.stderr)
    );
    assert_eq!(fs::read_to_string(&source).unwrap(), EXPECTED);
    assert_eq!(
        fs::metadata(&source).unwrap().permissions().mode() & 0o777,
        0o640
    );
}
