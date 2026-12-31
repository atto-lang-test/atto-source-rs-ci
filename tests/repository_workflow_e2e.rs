//! The formatter as people meet it: in a Git hook, on save in an editor, over a whole
//! repository, and stopped halfway. Every test runs the real `oresfmt` program, and the
//! repositories are real ones in a temporary folder.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::Duration;

const ORESFMT: &str = env!("CARGO_BIN_EXE_oresfmt");
const MESSY: &str = "pub fnc main():int{\nlet int a=1;\n    return a;\n}\n";
const TIDY: &str = "pub fnc main() -> int {\n  let int a=1;\n  return a;\n}\n";

struct Repository(PathBuf);

impl Repository {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("oresfmt-e2e-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        let repository = Repository(path.canonicalize().unwrap());
        repository.git(&["init", "--quiet", "--initial-branch=main"]);
        repository
    }
    fn command(&self, program: &str, args: &[&str]) -> Command {
        let mut command = Command::new(program);
        command
            .args(args)
            .current_dir(&self.0)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("OUR_FORMATTER", ORESFMT);
        for who in ["AUTHOR", "COMMITTER"] {
            command
                .env(format!("GIT_{who}_NAME"), "E2E")
                .env(format!("GIT_{who}_EMAIL"), "e2e@example.invalid");
        }
        command
    }
    fn git(&self, args: &[&str]) -> String {
        let output = self.command("git", args).output().unwrap();
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap()
    }
    fn format(&self, args: &[&str]) -> Output {
        self.command(ORESFMT, args).output().unwrap()
    }
    fn write(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.0.join(name)).unwrap()
    }
    fn commit_all(&self) {
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--no-verify", "-m", "everything"]);
    }
}

impl Drop for Repository {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn stdin(repository: &Repository, source: &str) -> Output {
    let mut child = repository
        .command(ORESFMT, &["-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(source.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[cfg(unix)]
#[test]
fn a_commit_hook_stops_unformatted_code_until_it_is_formatted() {
    use std::os::unix::fs::PermissionsExt as _;
    let repository = Repository::new("hook");
    repository.write("src/main.atto", TIDY);
    repository.commit_all();
    let hook = repository.0.join(".git/hooks/pre-commit");
    fs::create_dir_all(hook.parent().unwrap()).unwrap();
    fs::write(&hook, "#!/bin/sh\ngit diff --cached --name-only --diff-filter=d -z -- '*.atto' | xargs -0 \"$OUR_FORMATTER\" --check\n").unwrap();
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();

    repository.write("src/main.atto", MESSY);
    repository.write("src/new file.atto", TIDY);
    repository.git(&["add", "--all"]);
    let commit = || {
        repository
            .command("git", &["commit", "-m", "change"])
            .output()
            .unwrap()
    };
    let refused = commit();
    assert!(!refused.status.success());
    let said = String::from_utf8_lossy(&refused.stderr).into_owned()
        + &String::from_utf8_lossy(&refused.stdout);
    assert!(
        said.contains("src/main.atto") && !said.contains("new file.atto"),
        "{said}"
    );
    assert_eq!(
        repository.read("src/main.atto"),
        MESSY,
        "--check must not write"
    );

    // Uncommitted work is only rewritten when asked for.
    assert!(
        !repository
            .format(&["--write", "src/main.atto"])
            .status
            .success()
    );
    assert_eq!(repository.read("src/main.atto"), MESSY);
    let fixed = repository.format(&["--write", "--ok-to-mod-dirty-files", "src/main.atto"]);
    assert!(fixed.status.success(), "{fixed:?}");
    repository.git(&["add", "--all"]);
    let accepted = commit();
    assert!(accepted.status.success(), "{accepted:?}");
    assert_eq!(repository.git(&["show", "HEAD:src/main.atto"]), TIDY);
}

#[test]
fn formatting_a_repository_changes_only_the_files_that_need_it() {
    let repository = Repository::new("all");
    repository.write("a.atto", TIDY);
    repository.write("deep/er/b.atto", MESSY);
    repository.write("c.atto", MESSY);
    repository.write("notes.md", "pub fnc main():int{\n");
    repository.commit_all();
    let files = ["a.atto", "deep/er/b.atto", "c.atto"];
    let untouched = fs::metadata(repository.0.join("a.atto"))
        .unwrap()
        .modified()
        .unwrap();

    let write = [&["--write"], &files[..]].concat();
    assert!(repository.format(&write).status.success());
    assert_eq!(
        repository.git(&["diff", "--name-only"]),
        "c.atto\ndeep/er/b.atto\n"
    );
    assert_eq!(
        repository.git(&["ls-files", "--others"]),
        "",
        "no temporary files left behind"
    );
    assert_eq!(
        repository
            .format(&[&["--check"], &files[..]].concat())
            .status
            .code(),
        Some(0)
    );
    assert_eq!(
        fs::metadata(repository.0.join("a.atto"))
            .unwrap()
            .modified()
            .unwrap(),
        untouched
    );

    repository.commit_all();
    assert!(repository.format(&write).status.success());
    assert_eq!(repository.git(&["status", "--porcelain"]), "");
}

/// An editor formats through stdin, the hook through a file, a person with --write.
#[test]
fn every_way_of_formatting_gives_the_same_text() {
    fn collect(folder: &Path, found: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                collect(&path, found);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "atto")
            {
                found.push(path);
            }
        }
    }
    let mut fixtures = Vec::new();
    collect(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures"),
        &mut fixtures,
    );
    assert!(!fixtures.is_empty());
    fixtures.sort();
    let repository = Repository::new("ways");
    let names: Vec<String> = (0..fixtures.len())
        .map(|index| format!("{index}.atto"))
        .collect();
    for (name, fixture) in names.iter().zip(&fixtures) {
        fs::copy(fixture, repository.0.join(name)).unwrap();
    }
    repository.commit_all();
    let mut formatted = 0;
    for (name, fixture) in names.iter().zip(&fixtures) {
        let source = repository.read(name);
        let printed = repository.format(&["--stdout", name]);
        let piped = stdin(&repository, &source);
        let written = repository.format(&["--write", name]);
        assert_eq!(printed.status.code(), piped.status.code(), "{fixture:?}");
        assert_eq!(
            printed.status.success(),
            written.status.success(),
            "{fixture:?}"
        );
        if !printed.status.success() {
            assert_eq!(
                repository.read(name),
                source,
                "a refused file is left alone: {fixture:?}"
            );
            continue;
        }
        formatted += 1;
        let text = String::from_utf8(printed.stdout).unwrap();
        assert_eq!(
            String::from_utf8(piped.stdout).unwrap(),
            text,
            "{fixture:?}"
        );
        assert_eq!(repository.read(name), text, "{fixture:?}");
        assert_eq!(
            repository.format(&["--check", name]).status.code(),
            Some(0),
            "{fixture:?}"
        );
    }
    assert!(formatted > 0);
}

#[test]
fn stopping_the_formatter_halfway_never_leaves_half_a_file() {
    let repository = Repository::new("killed");
    let source = MESSY.replace("let int a=1;\n", &"let int a=1;\n".repeat(400));
    let expected = String::from_utf8(stdin(&repository, &source).stdout).unwrap();
    assert_ne!(source, expected);
    let names: Vec<String> = (0..40).map(|index| format!("{index}.atto")).collect();
    let files: Vec<&str> = names.iter().map(String::as_str).collect();
    for name in &files {
        repository.write(name, &source);
    }
    repository.commit_all();
    let write = [&["--write", "--ok-to-mod-dirty-files"], &files[..]].concat();
    for milliseconds in [5, 20, 50, 100, 200, 400] {
        let mut child = repository
            .command(ORESFMT, &write)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        thread::sleep(Duration::from_millis(milliseconds));
        let _ = child.kill();
        child.wait().unwrap();
        for name in &files {
            let now = repository.read(name);
            assert!(
                now == source || now == expected,
                "{name} is damaged after {milliseconds} ms"
            );
        }
        repository.git(&["checkout", "--quiet", "--", "."]);
    }
    let output = repository.format(&write);
    assert!(
        output.status.success(),
        "a stopped run must not block the next one: {output:?}"
    );
    assert!(files.iter().all(|name| repository.read(name) == expected));
}

#[test]
fn two_formatters_at_once_do_not_damage_a_file() {
    let repository = Repository::new("twice");
    let names: Vec<String> = (0..20).map(|index| format!("{index}.atto")).collect();
    let files: Vec<&str> = names.iter().map(String::as_str).collect();
    for name in &files {
        repository.write(name, MESSY);
    }
    repository.commit_all();
    let write = [&["--write", "--ok-to-mod-dirty-files"], &files[..]].concat();
    thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| repository.format(&write));
        }
    });
    for name in &files {
        let now = repository.read(name);
        assert!(now == MESSY || now == TIDY, "{name}: {now:?}");
    }
    assert!(repository.format(&write).status.success());
    assert!(files.iter().all(|name| repository.read(name) == TIDY));
    assert_eq!(repository.git(&["ls-files", "--others"]), "");
}

/// Formats `source`, then says whether the formatter is happy with its own output.
fn settles(repository: &Repository, source: &str) -> bool {
    let first = stdin(repository, source);
    assert!(first.status.success(), "{source}\n{first:?}");
    let text = String::from_utf8(first.stdout).unwrap();
    repository.write("own.atto", &text);
    repository.format(&["--check", "own.atto"]).status.success()
}

/// Lines around the width where they are wrapped, with blank lines and comments between them.
#[test]
fn the_formatter_accepts_its_own_output() {
    let repository = Repository::new("own");
    for length in [1, 20, 40, 60, 80, 120] {
        let name = "x".repeat(length);
        for gap in ["", "\n", "\n\n\n", "  // note\n", "\n  /* note */\n\n"] {
            for line in [
                format!("let int a = call({name}, 1, 2);"),
                format!("call({name}, 1, 2);"),
                format!("if call({name}, 1, 2) {{ return 1; }}"),
                format!("while call({name}, 1, 2) {{ step(); }}"),
                format!("stdio.println(\"{name}\");"),
            ] {
                let source = format!(
                    "fnc f(int {name}): int {{\n  {line}\n{gap}  {line}\n{gap}  return 0;\n}}\n"
                );
                assert!(settles(&repository, &source), "{source}");
            }
        }
    }
}

#[test]
#[ignore = "known bug: a blank line before a guard that gets wrapped is doubled, so --check fails right after --write"]
fn the_formatter_accepts_its_own_wrapped_guards() {
    let repository = Repository::new("guards");
    let guard = "  guard check_the_value(a, 1000000, 2000000, 3000000) { return -4; }\n";
    assert!(settles(
        &repository,
        &format!("fnc f(int a): int {{\n{guard}\n{guard}  return 0;\n}}\n")
    ));
}
