//! `--coverage=full` on programs that throw, raise, catch, recover, defer and
//! finally. Each probe must count exactly when its hook happens, and the
//! instrumented guest must behave like the plain one (atto.tool-hooks.v1 I2).
use std::{path::{Path, PathBuf}, process::{Command, Output}};

const PROGRAM: &str = r#"fnc raises(): int raises(Error) {
  raise Error("boom");
}
fnc throws(int v): int throws(Error) {
  if v > 1 then
    throw Error("t");
  fi
  return v;
}
fnc recovers(): int {
  defer { stdio.println("cleanup"); };
  recover |err, cursor| -> { return 40; };
  return raises();
}
fnc guarded(int v): int {
  let int out = 0;
  try {
    out = throws(v);
  } catch (Error e) {
    out = 2;
  } finally {
    stdio.println("finally");
  }
  return out;
}
fnc quiet(): int {
  defer { stdio.println("quiet"); };
  recover |err, cursor| -> { return 99; };
  try {
    return throws(0);
  } catch (Error e) {
    return 98;
  }
}
pub fnc main(): int { return recovers() + guarded(5) + guarded(1) + quiet(); }
"#;

// Prints `result|panic|host-call log` for one run of main, then, for an
// instrumented guest, one `kind symbol line count` row per non-region site.
const RUN: &str = r#"
const fs=require('node:fs'),[wasm,map]=process.argv.slice(1);
const m=new WebAssembly.Module(fs.readFileSync(wasm)),im={},log=[];let e;
for(const x of WebAssembly.Module.imports(m))(im[x.module]??={})[x.name]=(p,n)=>{
  log.push(x.name+':'+Buffer.from(e.memory.buffer,Number(p),Number(n)).toString());return false;};
e=new WebAssembly.Instance(m,im).exports;
const r=e.main();console.log(r+'|'+e.panic_code.value+'|'+log.join());
if(map){const s=JSON.parse(fs.readFileSync(map)).sites;
  if(Object.keys(e).filter(k=>/^__atto_cov_\d+$/.test(k)).length!==s.length)throw Error('export/map count');
  s.forEach((x,i)=>{if(x.kind==='error'||x.kind==='cleanup')
    console.log([x.kind,x.symbol,x.line,e['__atto_cov_'+i].value].join(' '));});}
"#;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("atto-cov-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn attoc(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_attoc")).current_dir(dir).args(args).output().unwrap()
}

fn ok(o: Output) -> String {
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap()
}

fn node(dir: &Path, args: &[&str]) -> String {
    ok(Command::new("node").current_dir(dir).args(["-e", RUN, "--"]).args(args).output().expect("Node required"))
}

const FULL: &[&str] = &["--coverage=full", "--coverage-map", "map.json", "--index", "facts.jsonl",
    "--index-unit", "p.atto", "p.atto", "-o", "cov.wasm"];

#[test]
fn error_and_cleanup_hooks_count_exactly_when_they_happen() {
    let dir = temp("error-hooks");
    std::fs::write(dir.join("p.atto"), PROGRAM).unwrap();
    ok(attoc(&dir, &["p.atto", "-o", "plain.wasm"]));
    ok(attoc(&dir, FULL));
    let plain = node(&dir, &["plain.wasm"]);
    let covered = node(&dir, &["cov.wasm", "map.json"]);
    let mut lines = covered.lines();
    assert_eq!(lines.next(), plain.lines().next(), "instrumentation changed behavior");
    assert!(plain.starts_with("43|0|"), "{plain}");
    let mut rows: Vec<&str> = lines.collect();
    rows.sort_unstable();
    assert_eq!(rows, [
        "cleanup guarded/1 17 2",   // finally: caught path and normal path
        "cleanup quiet/0 27 1",     // defer on a normal return
        "cleanup recovers/0 11 1",  // defer while unwinding
        "error guarded/1 17 1",     // catch: only guarded(5)
        "error quiet/0 28 0",       // recover registered, never invoked
        "error quiet/0 29 0",       // catch never entered
        "error raises/0 2 1",       // raise
        "error recovers/0 12 1",    // recover invoked
        "error throws/1 6 1",       // throw: only v = 5
    ]);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn actor_programs_still_fail_closed_without_guest_or_map() {
    let dir = temp("actor-refusal");
    let actor = include_str!("fixtures/pass/65-actor-bare-end-form.atto");
    std::fs::write(dir.join("p.atto"), actor).unwrap();
    ok(attoc(&dir, &["p.atto", "-o", "plain.wasm"]));
    let refused = attoc(&dir, FULL);
    assert!(!refused.status.success());
    assert!(String::from_utf8_lossy(&refused.stderr).contains("E_COVERAGE_UNSUPPORTED"));
    // The index sidecar is independent of coverage and may still be written.
    for f in ["cov.wasm", "map.json"] { assert!(!dir.join(f).exists(), "{f} written on refusal"); }
    std::fs::remove_dir_all(dir).unwrap();
}
