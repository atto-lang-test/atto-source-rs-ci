//! Shared sources use only the ownership spellings atto-spec admits:
//! `take!`, `borrow!`, `borrow! mut`, `share!`, `copy!`, or no word at all for
//! a parameter that is only read. `rt take` must be rejected by every compiler
//! (atto-spec spec/04-ownership-and-memory.md), and `borrow T name` without the
//! bang is not a parameter form in the specification.
use std::{fs, path::Path};

const RT_FORMS: [&str; 4] = ["take", "borrow", "copy", "share"];

/// Words of one line, without its `//` comment and string contents.
fn words(line: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if quoted => {
                chars.next();
            }
            '"' => quoted = !quoted,
            _ if quoted => {}
            '/' if chars.peek() == Some(&'/') => break,
            c if c.is_alphanumeric() || c == '_' || c == '!' => words.last_mut().unwrap().push(c),
            c if c.is_whitespace() => words.push(String::new()),
            // Punctuation separates words but is kept, so `(borrow)` is not a prefix.
            c => words.extend([c.to_string(), String::new()]),
        }
    }
    words.retain(|word| !word.is_empty());
    words
}

fn rejected(line: &str) -> Option<&'static str> {
    let is_word = |word: &str| word.starts_with(|c: char| c.is_alphabetic() || c == '_');
    let words = words(line);
    words.windows(2).find_map(|pair| {
        if pair[0] == "rt" && RT_FORMS.contains(&pair[1].trim_end_matches('!')) {
            Some("use take!, borrow!, copy! or share! instead of the rt form")
        } else if pair[0] == "borrow" && is_word(&pair[1]) {
            Some("write `T name`, `mut T name` or `borrow! T name`")
        } else {
            None
        }
    })
}

fn sources(directory: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "atto")
        {
            found.push(path);
        }
    }
}

#[test]
fn shared_sources_use_admitted_ownership_words() {
    let mut files = Vec::new();
    for root in ["stdlib", "tests/fixtures/guests"] {
        sources(Path::new(root), &mut files);
    }
    assert!(files.len() > 200, "only {} sources found", files.len());
    let mut problems = Vec::new();
    for file in files {
        for (number, line) in fs::read_to_string(&file).unwrap().lines().enumerate() {
            if let Some(advice) = rejected(line) {
                problems.push(format!("{}:{}: {advice}", file.display(), number + 1));
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn the_check_sees_each_rejected_form() {
    for line in [
        "fnc f(borrow String value): int {",
        "      borrow Array<int> left, int count",
        "fnc f(borrow mut buffer.ByteBuffer dest): void {",
        "return Ok(rt take output);",
        "val a = rt borrow b;",
    ] {
        assert!(rejected(line).is_some(), "{line}");
    }
    for line in [
        "fnc f(borrow! mut String value, take! T next): int {",
        "return take! result; // was rt take result",
        "throw! new Error(\"rt take and borrow String\");",
        "val int borrow = 1; return borrow;",
    ] {
        assert!(rejected(line).is_none(), "{line}");
    }
}

/// A library unit gets its namespace from its folder, so its file carries no
/// `use namespace` header (atto-spec language/core-alloc-std-libraries-v1.md, section 3).
fn has_namespace_header(source: &str) -> bool {
    source
        .lines()
        .any(|line| words(line).starts_with(&["use".to_string(), "namespace".to_string()]))
}

#[test]
fn library_units_have_no_namespace_header() {
    let mut files = Vec::new();
    sources(Path::new("stdlib"), &mut files);
    let found: Vec<_> = files
        .iter()
        .filter(|file| has_namespace_header(&fs::read_to_string(file).unwrap()))
        .map(|file| file.display().to_string())
        .collect();
    assert!(
        found.is_empty(),
        "remove the `use namespace` header: {}",
        found.join(", ")
    );
    assert!(has_namespace_header(
        "// unit\nuse namespace atto_alloc_set;\n"
    ));
    assert!(!has_namespace_header(
        "// use namespace x;\nimport namespace x from \"atto.core/x\";\n"
    ));
}
