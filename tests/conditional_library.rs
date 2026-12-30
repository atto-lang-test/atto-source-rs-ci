use atto_compiler::{compile, compile_with_imports};
use std::{io::Write, path::Path, process::{Command, Stdio}};

#[test]
fn freestanding_guests() {
    for source in [
        include_str!("fixtures/core-alloc-std-v2/01-core-size-boundaries.atto"),
        include_str!("fixtures/core-alloc-std-v2/02-core-overflow-guards.atto"),
        "import namespace byte_bounds from core.byte_bounds; pub fnc main(): int { const ok = byte_bounds.byte_range_valid(4, 3, 1); const bad = byte_bounds.byte_range_valid(4, 4, 1); return if bad then 0 elif ok then 1 else 0 fi; }",
    ] {
        let wasm = compile(source).unwrap_or_else(|e| panic!("{source}: {e}"));
        let mut child = Command::new("node").args(["-e", r#"
            const assert=require('node:assert/strict');
            const mod=new WebAssembly.Module(require('node:fs').readFileSync(0));
            assert.deepEqual(WebAssembly.Module.imports(mod),[]);
            const x=new WebAssembly.Instance(mod,{}).exports;
            assert.equal(x.main(),1n);
            assert.equal(x.panic_code.value,0);
        "#]).stdin(Stdio::piped()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(&wasm).unwrap();
        assert!(child.wait().unwrap().success());
    }
}

#[test]
fn reserved_units_never_fall_back_to_files() {
    for header in [
        "import module size_math from core.size_math;",
        "import namespace size_math from pkg 'core.size_math';",
        "import namespace byte_region from alloc.byte_region;",
        "import namespace byte_ops from std.byte_ops;",
    ] {
        let source = format!("{header} pub fnc main(): int {{ return 1; }}");
        assert!(compile_with_imports(&source, Path::new("main.atto"), |_| panic!("unexpected file lookup")).is_err(), "{source}");
    }
}
