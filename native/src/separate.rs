//! Opt-in SC-01 local ABI. Matching symbols check compatibility only.
//! The build driver must independently authenticate headers and objects.
use crate::{codegen, effects, frontend, mir, static_facts::sha256_hex};
use serde::{Deserialize, Serialize};
const LEGACY_ABI: &str = "atto-sc01-v1:checked-i64-by-value:sync:nonblocking:noheap:may-trap";
const ABI: &str = "atto-sc01-v2:baseline:checked-i64-by-value:sync:nonblocking:noheap:may-trap";
const RESERVED: &str = "__atto_sc01_";

pub(crate) enum Boundary {
    Producer(String),
    Consumer(Vec<(String, usize, String)>),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    abi: String,
    target: String,
    provider: String,
    package: String,
    exports: Vec<(String, usize)>,
}

fn identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && !s.as_bytes()[0].is_ascii_digit()
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn target() -> Result<String, String> {
    let isa = cranelift::native::builder().map_err(str::to_owned)?;
    Ok(isa.triple().to_string())
}

impl Header {
    fn canonical(&self) -> Result<String, String> {
        let name = self.package.strip_prefix('@').unwrap_or(&self.package);
        if (self.abi != ABI && self.abi != LEGACY_ABI)
            || self.target != target()?
            || !identifier(&self.provider)
            || name.len() > 255
            || !name.contains('.')
            || !name.split('.').all(identifier)
            || self.exports.is_empty()
            || self.exports.len() > 128
            || self.exports.windows(2).any(|w| w[0].0 >= w[1].0)
            || self
                .exports
                .iter()
                .any(|(n, a)| !identifier(n) || n == "main" || n.starts_with(RESERVED) || *a > 16)
        {
            return Err("invalid or incompatible scalar interface".into());
        }
        serde_json::to_string(self).map_err(|e| e.to_string())
    }
}

// Keep v1 consumers interoperable with previously emitted libraries.
// The v2 prefix excludes the export list so unrelated declarations do
// not invalidate existing relocations. Delimiters cannot occur in names.
fn prefix(h: &Header, header: &str) -> String {
    if h.abi == LEGACY_ABI {
        return format!("{RESERVED}{}_", sha256_hex(header.as_bytes()));
    }
    let identity = format!("{}|{}|{}|{}", h.abi, h.target, h.provider, h.package);
    format!("{RESERVED}v2_{}", sha256_hex(identity.as_bytes()))
}

pub(crate) fn symbol(prefix: &str, name: &str, arity: usize) -> String {
    if prefix.ends_with('_') {
        return format!("{prefix}{name}");
    }
    let signature = format!("{prefix}|{name}|{arity}");
    format!("{RESERVED}v2_{}_{name}", sha256_hex(signature.as_bytes()))
}

/// Build-time content pin for a canonical header and the exact native bytes.
/// The expected pin must come from an independently trusted lock or driver.
pub fn artifact_pin(header: &str, object: &[u8]) -> String {
    let input = format!(
        "atto-native-pair-v1:{}:{}",
        sha256_hex(header.as_bytes()),
        sha256_hex(object)
    );
    sha256_hex(input.as_bytes())
}

pub const MAX_OBJECT_BYTES: usize = 16 * 1024 * 1024;

/// On success the caller must link the same object slice, never reopen a path.
pub fn pinned_consumer(
    provider: &str,
    package: &str,
    expected: &str,
    header: &str,
    object: &[u8],
    src: &str,
) -> Result<Vec<u8>, String> {
    check_pin(expected, header, object)?;
    consumer(provider, package, header, src)
}

fn check_pin(expected: &str, header: &str, object: &[u8]) -> Result<(), String> {
    if header.len() > 32768
        || object.is_empty()
        || object.len() > MAX_OBJECT_BYTES
        || expected.len() != 64
        || expected != artifact_pin(header, object)
    {
        return Err("native artifact pin mismatch or invalid size".into());
    }
    Ok(())
}

fn parse(src: &str) -> Result<frontend::Program, String> {
    let ast = frontend::parse(src).map_err(|e| e.to_string())?;
    if ast.functions.iter().any(|f| f.name.starts_with(RESERVED)) {
        return Err("reserved linkage prefix".into());
    }
    Ok(ast)
}

/// Export checked public functions. Private helpers retain local linkage.
pub fn library(provider: &str, package: &str, src: &str) -> Result<(String, Vec<u8>), String> {
    let module = mir::lower(parse(src)?).map_err(|e| e.to_string())?;
    if module.functions.iter().any(|f| f.symbol == "main") {
        return Err("library cannot define main".into());
    }
    effects::export_effect_ir_checked(&module)?;
    let mut exports: Vec<_> = module
        .functions
        .iter()
        .filter(|f| f.exported)
        .map(|f| (f.symbol.clone(), f.params.len()))
        .collect();
    exports.sort();
    let h = Header {
        abi: ABI.into(),
        target: target()?,
        provider: provider.into(),
        package: package.into(),
        exports,
    };
    let header = h.canonical()?;
    let bytes = codegen::emit_separate(&module, &Boundary::Producer(prefix(&h, &header)))?;
    Ok((header, bytes))
}

/// Import signatures into MIR without adding synthetic function bodies.
pub fn consumer(provider: &str, package: &str, header: &str, src: &str) -> Result<Vec<u8>, String> {
    let h = decode(header)?;
    if h.provider != provider || h.package != package {
        return Err("mismatched scalar interface".into());
    }
    let base = prefix(&h, header);
    compile_client(
        src,
        h.exports
            .into_iter()
            .map(|(name, arity)| {
                let link = symbol(&base, &name, arity);
                (name, arity, link)
            })
            .collect(),
    )
}

fn decode(header: &str) -> Result<Header, String> {
    if header.len() > 32768 {
        return Err("header exceeds budget".into());
    }
    let h: Header = serde_json::from_str(header).map_err(|e| e.to_string())?;
    if h.canonical()? != header {
        return Err("noncanonical or mismatched scalar interface".into());
    }
    Ok(h)
}

fn compile_client(src: &str, imports: Vec<(String, usize, String)>) -> Result<Vec<u8>, String> {
    let modules: std::collections::BTreeSet<_> = imports
        .iter()
        .filter_map(|(name, _, _)| name.split_once('.').map(|v| v.0))
        .collect();
    let ast = if modules.is_empty() {
        parse(src)?
    } else {
        let ast = frontend::parse_modules(src).map_err(|e| e.to_string())?;
        if ast.functions.iter().any(|f| {
            f.name.starts_with(RESERVED)
                || modules.contains(f.name.as_str())
                || f.params.iter().any(|n| modules.contains(n.as_str()))
                || f.locals.iter().any(|l| modules.contains(l.name.as_str()))
        }) {
            return Err("reserved name or shadowed module".into());
        }
        ast
    };
    if !ast
        .functions
        .iter()
        .any(|f| f.name == "main" && f.params.is_empty())
        || ast.functions.iter().any(|f| f.exported && f.name != "main")
    {
        return Err("consumer requires zero-argument main as sole entry".into());
    }
    let signatures: Vec<_> = imports
        .iter()
        .map(|(name, a, _)| (name.clone(), *a))
        .collect();
    let module =
        mir::lower_importing(ast, Default::default(), &signatures).map_err(|e| e.to_string())?;
    effects::export_effect_ir_checked(&module)?;
    codegen::emit_separate(&module, &Boundary::Consumer(imports))
}

/// A driver-supplied snapshot. Pins must come from a trusted source outside
/// the package. The caller links these exact bytes after successful checking.
pub struct PackageInput<'a> {
    pub pin: &'a str,
    pub header: &'a str,
    pub object: &'a [u8],
}

pub const MAX_PACKAGES: usize = 16;
pub const TOTAL_OBJECT_BYTES: usize = 64 * 1024 * 1024;

fn skip_trivia(mut s: &str) -> &str {
    loop {
        s = s.trim_start_matches([
            ' ', '\t', '\r', '\n', '\u{c}', '\u{85}', '\u{2028}', '\u{2029}',
        ]);
        if !s.starts_with("//") {
            return s;
        }
        s = &s[s
            .find(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'])
            .unwrap_or(s.len())..];
    }
}

/// Bounded leading import declarations only. Keep source offsets for
/// diagnostics and never derive a filesystem path from the package name.
pub fn packages(inputs: &[PackageInput<'_>], src: &str) -> Result<Vec<u8>, String> {
    use std::collections::{BTreeMap, BTreeSet};
    if inputs.is_empty() || inputs.len() > MAX_PACKAGES || src.len() > frontend::MAX_SOURCE_BYTES {
        return Err("package or source budget exceeded".into());
    }
    let mut available = BTreeMap::new();
    let mut remaining = TOTAL_OBJECT_BYTES;
    for input in inputs {
        remaining = remaining
            .checked_sub(input.object.len())
            .ok_or("package byte budget exceeded")?;
        check_pin(input.pin, input.header, input.object)?;
        let h = decode(input.header)?;
        let base = prefix(&h, input.header);
        if available
            .insert((h.provider, h.package), (base, h.exports))
            .is_some()
        {
            return Err("duplicate package identity".into());
        }
    }
    if src.bytes().any(|b| matches!(b, 0 | 0x1b | 0x7f)) {
        return Err("invalid source control".into());
    }
    let mut bindings = BTreeSet::new();
    let prepared = frontend::without_block_comments(src).map_err(|e| e.to_string())?;
    let mut rest = skip_trivia(&prepared);
    let mut selected = BTreeMap::new();
    let mut used = BTreeSet::new();
    while rest
        .strip_prefix("import")
        .is_some_and(|r| r.starts_with(char::is_whitespace))
    {
        if selected.len() >= 128 {
            return Err("import budget exceeded".into());
        }
        let (line, tail) = rest.split_once(';').ok_or("unterminated package import")?;
        let words: Vec<_> = line.split_whitespace().take(9).collect();
        let (module, name, alias, selector, raw) = match words.as_slice() {
            ["import", "fnc", name, "from", selector, raw] => {
                (false, *name, *name, *selector, *raw)
            }
            ["import", "module", name, "from", selector, raw] => {
                (true, *name, *name, *selector, *raw)
            }
            ["import", "module", name, "as", alias, "from", selector, raw] => {
                (true, *name, *alias, *selector, *raw)
            }
            _ => return Err("expected function or module import".into()),
        };
        if !identifier(alias)
            || !frontend::import_identifier(alias)
            || alias.starts_with(RESERVED)
            || alias == "main"
        {
            return Err("invalid import binding".into());
        }
        if !bindings.insert(alias) {
            return Err("ambiguous or duplicate import binding".into());
        }
        let provider = if selector == "pkg" {
            "zed"
        } else {
            selector
                .strip_prefix("pkg:")
                .ok_or("invalid provider selector")?
        };
        let package = raw
            .strip_prefix('\'')
            .and_then(|s| s.strip_suffix('\''))
            .unwrap_or(raw);
        let key = (provider.to_owned(), package.to_owned());
        let (base, exports) = available
            .get(&key)
            .ok_or("package absent from pinned inputs")?;
        if module {
            // Flat headers expose exactly one root module.
            if package.rsplit('.').next() != Some(name) {
                return Err("module is not exported".into());
            }
            if selected.len() + exports.len() > 128 {
                return Err("import budget exceeded".into());
            }
            for (member, arity) in exports {
                selected.insert(
                    format!("{alias}.{member}"),
                    (*arity, symbol(base, member, *arity)),
                );
            }
        } else {
            let (_, arity) = exports
                .iter()
                .find(|(n, _)| n == name)
                .ok_or("function is not exported")?;
            selected.insert(name.to_owned(), (*arity, symbol(base, name, *arity)));
        }
        used.insert(key);
        rest = skip_trivia(tail);
    }
    if used.len() != available.len() {
        return Err("unused package input".into());
    }
    let offset = prepared.len() - rest.len();
    let body = " ".repeat(offset) + &src[offset..];
    compile_client(
        &body,
        selected.into_iter().map(|(n, (a, l))| (n, a, l)).collect(),
    )
}
