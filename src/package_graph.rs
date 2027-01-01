//! Packages that a package names in `[dependencies]`, as one checked graph.
//!
//! Rules: atto-spec language/package-dependencies-v1.md. This file reads no
//! disk: the caller supplies each folder's manifest. Only `path` dependencies
//! are followed. A version without a path needs `.atto.lock`, which this
//! compiler does not read yet, so it is refused with `E_PACKAGE_LOCK`.
use crate::diag::{Diagnostic, Pos};
use crate::package_resolver::PackageManifest;
use std::collections::BTreeMap;

type R<T> = Result<T, Diagnostic>;

/// Packages in one build, the root included.
pub const MAX_PACKAGES: usize = 256;
/// Linked files of a dependency live below this folder, which no source may name.
pub(crate) const PREFIX: &str = "__atto_pkg/";

pub(crate) fn error(code: &'static str, message: impl Into<String>) -> Diagnostic {
    Diagnostic::new(Pos { line: 1, col: 1 }, code, message)
}

/// `@org.project.package`: three components, lower case, joined by dots.
pub fn name_ok(name: &str) -> bool {
    let Some(rest) = name.strip_prefix('@') else { return false };
    rest.split('.').count() == 3 && rest.split('.').all(|part| {
        let bytes = part.as_bytes();
        (1..=64).contains(&bytes.len())
            && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit())
            && bytes.iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'))
    })
}

/// `MAJOR.MINOR.PATCH` in decimal, without leading zeros.
pub fn version_ok(version: &str) -> bool {
    version.split('.').count() == 3 && version.split('.').all(|part| {
        (1..=9).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit()) && (part == "0" || !part.starts_with('0'))
    })
}

/// One value of `[dependencies]`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dependency {
    pub path: Option<String>,
    pub version: Option<String>,
}

/// A quoted string at the start of `text`, and what follows it.
fn quoted(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix('"')?;
    let (value, rest) = rest.split_at(rest.find('"')?);
    (!value.contains('\\')).then_some((value, &rest[1..]))
}

/// Parse `"1.4.2"` or `{ path = "../baz", version = "1.0.0" }`.
pub(crate) fn parse_dependency(name: &str, value: &str) -> R<Dependency> {
    let bad = |why: &str| error("E_PACKAGE_MANIFEST", format!("dependency '{name}': {why}"));
    if !name_ok(name) {
        return Err(bad("a package name is \"@org.project.package\", in lower case"));
    }
    let ends = |rest: &str| rest.trim().is_empty() || rest.trim().starts_with('#');
    let mut found = Dependency::default();
    let value = value.trim();
    if let Some((version, rest)) = quoted(value) {
        if !ends(rest) { return Err(bad("unexpected text after the version")); }
        found.version = Some(version.to_owned());
    } else {
        let form = "write \"1.4.2\" or { path = \"../folder\" }";
        let mut rest = value.strip_prefix('{').ok_or_else(|| bad(form))?.trim_start();
        loop {
            let (key, after) = rest.split_once('=').ok_or_else(|| bad(form))?;
            let (text, after) = quoted(after.trim_start()).ok_or_else(|| bad("values are strings without '\\'"))?;
            let slot = match key.trim() {
                "path" => &mut found.path,
                "version" => &mut found.version,
                "source" | "npm" => return Err(error("E_PACKAGE_LOCK", format!(
                    "dependency '{name}' comes from a package source, which needs .atto.lock. This compiler follows only 'path' dependencies"))),
                other => return Err(bad(&format!("unknown key '{other}'"))),
            };
            if slot.replace(text.to_owned()).is_some() { return Err(bad("a key is written twice")); }
            rest = after.trim_start();
            if let Some(next) = rest.strip_prefix(',') { rest = next.trim_start(); continue; }
            let after = rest.strip_prefix('}').ok_or_else(|| bad(form))?;
            if !ends(after) { return Err(bad("unexpected text after '}'")); }
            break;
        }
    }
    if let Some(version) = found.version.as_deref().filter(|v| !version_ok(v)) {
        return Err(bad(&format!("'{version}' is not an exact version such as 1.4.2")));
    }
    if let Some(path) = &found.path {
        let part_ok = |part: &str| !part.is_empty()
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'));
        if path.len() > 256 || !path.split('/').all(part_ok) {
            return Err(bad("the path is relative and uses '/', letters, digits, '_', '-' and '.'"));
        }
    }
    Ok(found)
}

/// Fold `.` and `..` of `path`, as text, onto the absolute folder `base`.
/// Also returns the folders that `path` itself names, which may not be symlinks.
pub(crate) fn join(base: &str, path: &str) -> Option<(String, usize)> {
    let mut parts: Vec<&str> = base.split('/').collect();
    let mut kept = parts.len();
    for part in path.split('/') {
        match part {
            "." => {}
            ".." => { if parts.len() <= 1 { return None; } parts.pop(); kept = kept.min(parts.len()); }
            name => parts.push(name),
        }
    }
    Some((parts.join("/"), parts.len() - kept))
}

#[derive(Clone, Debug)]
pub struct Package {
    /// The package's folder, in the form the caller gave the root's.
    pub folder: String,
    pub manifest: PackageManifest,
}

/// The root package and everything it reaches, checked before any source is parsed.
#[derive(Clone, Debug)]
pub struct PackageGraph {
    pub root: String,
    pub packages: BTreeMap<String, Package>,
}

/// Reads the manifest of the folder that a path dependency names. The second
/// argument is how many of its last components the path named itself.
/// `None` means that there is no package in that folder.
pub type Load<'a> = dyn FnMut(&str, usize) -> R<Option<PackageManifest>> + 'a;

impl PackageGraph {
    pub fn resolve(folder: &str, manifest: PackageManifest, load: &mut Load<'_>) -> R<Self> {
        let root = manifest.name.clone();
        let mut graph = Self { root: root.clone(), packages: BTreeMap::new() };
        graph.visit(folder.to_owned(), manifest, &mut Vec::new(), load)?;
        Ok(graph)
    }

    fn visit(&mut self, folder: String, manifest: PackageManifest, open: &mut Vec<String>, load: &mut Load<'_>) -> R<()> {
        let name = manifest.name.clone();
        if !manifest.dependencies.is_empty() || !open.is_empty() {
            if !name_ok(&name) {
                return Err(error("E_PACKAGE_MANIFEST", format!(
                    "package '{name}' has or is a dependency, so its name must be \"@org.project.package\"")));
            }
            if !version_ok(&manifest.version) {
                return Err(error("E_PACKAGE_MANIFEST", format!("package '{name}': '{}' is not a version such as 1.0.0", manifest.version)));
            }
        }
        if self.packages.len() >= MAX_PACKAGES {
            return Err(error("E_SOURCE_LIMIT", format!("more than {MAX_PACKAGES} packages in one build")));
        }
        let wanted = manifest.dependencies.clone();
        self.packages.insert(name.clone(), Package { folder: folder.clone(), manifest });
        open.push(name.clone());
        for (wants, entry) in &wanted {
            let Some(path) = &entry.path else {
                return Err(error("E_PACKAGE_LOCK", format!(
                    "'{name}' asks for '{wants}' version {}, which needs .atto.lock. This compiler follows only 'path' dependencies",
                    entry.version.as_deref().unwrap_or("?"))));
            };
            let (at, named) = join(&folder, path).ok_or_else(|| error("E_PACKAGE_MANIFEST",
                format!("dependency '{wants}' of '{name}': the path leaves the disk")))?;
            if let Some(known) = self.packages.get(wants) {
                if known.folder != at {
                    return Err(error("E_PACKAGE_CONFLICT", format!(
                        "two folders for '{wants}': '{}' and '{at}', asked for by '{name}'", known.folder)));
                }
                if let Some(version) = entry.version.as_deref().filter(|v| *v != known.manifest.version) {
                    return Err(error("E_PACKAGE_CONFLICT", format!(
                        "'{name}' asks for '{wants}' version {version}, but the build has {}", known.manifest.version)));
                }
                if open.contains(wants) {
                    let from = open.iter().position(|n| n == wants).unwrap_or(0);
                    return Err(error("E_PACKAGE_CYCLE", format!("packages depend on each other: {} -> {wants}", open[from..].join(" -> "))));
                }
                continue;
            }
            let found = load(&at, named)?.ok_or_else(|| error("E_PACKAGE_MISSING", format!(
                "'{name}' asks for '{wants}', but '{path}' has no .atto.pkg.toml")))?;
            if found.name != *wants {
                return Err(error("E_PACKAGE_IDENTITY", format!("'{name}' asks for '{wants}', but '{path}' holds '{}'", found.name)));
            }
            if let Some(version) = entry.version.as_deref().filter(|v| *v != found.version) {
                return Err(error("E_PACKAGE_IDENTITY", format!(
                    "'{name}' asks for '{wants}' version {version}, but '{path}' holds {}", found.version)));
            }
            self.visit(at, found, open, load)?;
        }
        open.pop();
        Ok(())
    }

    /// The package that owns a linked file, and the file's path inside it.
    pub(crate) fn owner<'a>(&self, path: &'a str) -> (&Package, &'a str) {
        let (name, file) = split(path);
        let name = name.map_or_else(|| self.root.clone(), |n| format!("@{n}"));
        (&self.packages[&name], file)
    }

    /// The linked path of `file` in package `name`.
    pub(crate) fn linked_path(&self, name: &str, file: &str) -> String {
        if name == self.root { file.to_owned() } else { format!("{PREFIX}{}/{file}", &name[1..]) }
    }
}

/// Split a linked path into its dependency's name, without `@`, and the rest.
pub(crate) fn split(path: &str) -> (Option<&str>, &str) {
    match path.strip_prefix(PREFIX).and_then(|rest| rest.split_once('/')) {
        Some((name, file)) => (Some(name), file),
        None => (None, path),
    }
}

/// Show `@acme.bar.baz/src/lib.atto` in a message, not the internal folder.
pub(crate) fn readable(mut diagnostic: Diagnostic) -> Diagnostic {
    if diagnostic.message.contains(PREFIX) { diagnostic.message = diagnostic.message.replace(PREFIX, "@"); }
    diagnostic
}

impl PackageManifest {
    /// The published namespace that an import selects, and its entry file.
    /// `source` is the quoted text after `pkg`; `selector` is a namespace name.
    pub fn select<'a>(&'a self, source: &str, selector: &str) -> R<(&'a str, &'a str)> {
        let missing = |what: String| {
            let names: Vec<_> = self.namespace_entries().map(|(name, _)| name).collect();
            let list = if names.is_empty() { "nothing".to_owned() } else { names.join(", ") };
            error("E_PACKAGE_NAMESPACE", format!("'{}' has no {what}. It publishes: {list}", self.name))
        };
        let of = |key: &str| self.namespace_entries().find(|(name, _)| *name == key);
        if let Some((_, subpath)) = source.split_once('/') {
            if selector == "default" { return Err(missing(format!("default namespace at '{subpath}'"))); }
            return self.exported_subpath(subpath).map_err(|_| missing(format!("subpath '{subpath}'")));
        }
        if let Some(found) = of(selector) { return Ok(found); }
        if let Some((_, last)) = selector.rsplit_once('.') {
            let mut same = self.namespace_entries()
                .filter(|(name, _)| *name != "default" && name.rsplit('.').next() == Some(last));
            if let (Some(found), None) = (same.next(), same.next()) { return Ok(found); }
        }
        Err(missing(if selector == "default" { "default namespace".into() } else { format!("namespace '{selector}'") }))
    }
}
