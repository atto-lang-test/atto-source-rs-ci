//! Opt-in SC-01 local ABI. Matching symbols check compatibility only.
//! The build driver must independently authenticate headers and objects.
use crate::{codegen, effects, frontend, mir, static_facts::sha256_hex};
use serde::{Deserialize, Serialize};
const LEGACY_ABI: &str = "atto-sc01-v1:checked-i64-by-value:sync:nonblocking:noheap:may-trap";
const ABI: &str = "atto-sc01-v2:baseline:checked-i64-by-value:sync:nonblocking:noheap:may-trap";
const RESERVED: &str = "__atto_sc01_";

pub(crate) enum Boundary {
    Producer(String),
    Consumer(String, Vec<(String, usize)>),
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
    if header.len() > 32768
        || object.is_empty()
        || object.len() > MAX_OBJECT_BYTES
        || expected.len() != 64
        || expected != artifact_pin(header, object)
    {
        return Err("native artifact pin mismatch or invalid size".into());
    }
    consumer(provider, package, header, src)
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
    if header.len() > 32768 {
        return Err("header exceeds budget".into());
    }
    let h: Header = serde_json::from_str(header).map_err(|e| e.to_string())?;
    if h.provider != provider || h.package != package || h.canonical()? != header {
        return Err("noncanonical or mismatched scalar interface".into());
    }
    let ast = parse(src)?;
    if !ast
        .functions
        .iter()
        .any(|f| f.name == "main" && f.params.is_empty())
        || ast.functions.iter().any(|f| f.exported && f.name != "main")
    {
        return Err("consumer requires zero-argument main as sole entry".into());
    }
    let module =
        mir::lower_importing(ast, Default::default(), &h.exports).map_err(|e| e.to_string())?;
    effects::export_effect_ir_checked(&module)?;
    codegen::emit_separate(&module, &Boundary::Consumer(prefix(&h, header), h.exports))
}
