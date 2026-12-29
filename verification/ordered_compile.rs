//! Build with rustc --edition=2021. Only trusted compiler modules are linked.
#![allow(dead_code)]
#[path = "../src/diag.rs"]
mod diag;
#[path = "../src/lexer.rs"]
mod lexer;
#[path = "../src/ordered_output.rs"]
mod ordered_output;
#[path = "../src/runtime_parking_effects.rs"]
mod runtime_parking_effects;
fn main() {
    let source = include_str!("ordered_guest.atto");
    let compile = ordered_output::compile;
    let program = compile(source).unwrap();
    assert!(program.effects.runtime_park && !program.effects.explicit_suspend);
    for (from, to, code) in [
        ("let admission = ", "", "E_UNCHECKED_ADMISSION"),
        ("return admission", "return lost", "E_UNCHECKED_ADMISSION"),
        ("nb stdio", "nb! stdio", "E_NONBLOCKING_VARIANT_UNAVAILABLE"),
        ("nb stdio", "nb other", "E_NONBLOCKING_VARIANT_UNAVAILABLE"),
        (
            "\"B\"",
            "network.fetch()",
            "E_NONBLOCKING_EXPRESSION_UNRESOLVED",
        ),
        ("let admission", "let stdio", "E_OUTPUT_BINDING"),
        ("}", "} extra", "E_OUTPUT_TRAILING"),
    ] {
        assert_eq!(compile(&source.replace(from, to)).err().unwrap().code, code);
    }
    let immediate = compile(include_str!("ordered_peer.atto")).unwrap();
    assert!(!immediate.effects.requires_resumable_frame());
    assert!(!immediate.rust.contains(".await"));
    print!("{}", program.rust);
    assert!(!immediate.rust.contains("async fn"));
    println!("mod peer_guest {{ use super::*; {} }}", immediate.rust);
}
