//! `match` over `Option` and `Result`, compiled by the nominal front end to a
//! native object, linked with a small C host and run.
use std::{
    fs,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

/// A record store that aborts on a wrong handle, type, shape or field, and the
/// text calls that a program without text still opens and closes.
const HOST: &str = r#"
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
typedef struct { int64_t schema, fields, values[32]; uint64_t writable; } Record;
static Record records[4096];
static int64_t count;
static Record *find(int64_t handle, int64_t schema) {
    if (handle < 1 || handle > count || records[handle - 1].schema != schema) abort();
    return &records[handle - 1];
}
int64_t ores_record_region_begin(void) { return 0; }
int64_t ores_record_region_end(void) { return 0; }
int64_t ores_record_new_mutable(int64_t schema, int64_t fields, const int64_t *values, uint64_t writable) {
    if (count == 4096 || fields < 0 || fields > 32) abort();
    Record *record = &records[count++];
    record->schema = schema; record->fields = fields; record->writable = writable;
    for (int64_t i = 0; i < fields; ++i) record->values[i] = values[i];
    return count;
}
int64_t ores_record_new(int64_t schema, int64_t fields, const int64_t *values) {
    return ores_record_new_mutable(schema, fields, values, 0);
}
int64_t ores_record_check(int64_t handle, int64_t schema) { find(handle, schema); return 0; }
int64_t ores_record_check_shape(int64_t handle, int64_t schema, int64_t fields) {
    if (find(handle, schema)->fields != fields) abort();
    return 0;
}
int64_t ores_record_get(int64_t handle, int64_t schema, int64_t field) {
    Record *record = find(handle, schema);
    if (field < 0 || field >= record->fields) abort();
    return record->values[field];
}
int64_t ores_record_set(int64_t handle, int64_t schema, int64_t field, int64_t value) {
    Record *record = find(handle, schema);
    if (!(record->writable >> field & 1)) abort();
    record->values[field] = value;
    return 0;
}
int64_t ores_string_region_begin(int64_t console) { (void)console; return 0; }
int64_t ores_string_region_end(void) { return 0; }
int32_t ores_string_region_is_healthy(void) { return 1; }
static const char *texts[64];
int64_t ores_string_literal(const char *data, int64_t size) {
    static int64_t used; (void)size;
    if (used == 64) abort();
    texts[used] = data; return ++used;
}
int64_t ores_string_scalar_length(int64_t text) { (void)text; abort(); }
int64_t ores_string_from_i64(void) { abort(); }
int64_t ores_string_from_bool(void) { abort(); }
int64_t ores_string_concat(void) { abort(); }
int64_t ores_string_equal(int64_t left, int64_t right) { return texts[left - 1][0] == texts[right - 1][0]; }
int64_t ores_string_starts_with(void) { abort(); }
int64_t ores_string_replace_literal(void) { abort(); }
int32_t oreslang_nominal_entry_v1(int64_t *);
int main(void) {
    int64_t value = -77;
    if (oreslang_nominal_entry_v1(&value) != 0) return 9;
    printf("%lld\n", (long long)value);
    return 0;
}
"#;

const PRELUDE: &str = "
fnc half(int x): Option<int> {
  if (x & 1) == 1 do return None; fi
  return Some(Integer.div_trunc(x, 2));
}
fnc checked(int x): Result<int, int> {
  if x < 0 do return Err(x); fi
  return Ok(x);
}
define class Counter as
  pub let int calls = 0;
  pub next(mut self)(): Option<int> { set self.calls <- self.calls + 1; return Some(self.calls); }
end
";

fn scratch() -> std::path::PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let directory = std::env::temp_dir().join(format!(
        "atto-option-match-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir(&directory).unwrap();
    directory
}

fn compile(source: &str) -> Result<Vec<u8>, String> {
    let directory = scratch();
    let path = directory.join("guest.atto");
    fs::write(&path, format!("{PRELUDE}{source}")).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_orescranelift"))
        .arg("emit-hosted-nominal-object-v1")
        .arg(&path)
        .output()
        .unwrap();
    fs::remove_dir_all(&directory).unwrap();
    if out.status.success() {
        return Ok(out.stdout);
    }
    assert!(out.stdout.is_empty(), "rejected source wrote an object");
    Err(String::from_utf8_lossy(&out.stderr).into_owned())
}

fn run(source: &str) -> i64 {
    let object = compile(source).unwrap_or_else(|error| panic!("{source}\n{error}"));
    let directory = scratch();
    let file = |name: &str| directory.join(name);
    fs::write(file("host.c"), HOST).unwrap();
    fs::write(file("guest.o"), object).unwrap();
    let link = Command::new("cc")
        .args([file("host.c"), file("guest.o")])
        .arg("-o")
        .arg(file("guest"))
        .output()
        .unwrap();
    assert!(
        link.status.success(),
        "{}",
        String::from_utf8_lossy(&link.stderr)
    );
    let out = Command::new(file("guest")).output().unwrap();
    fs::remove_dir_all(&directory).unwrap();
    assert!(out.status.success(), "{source}\n{out:?}");
    String::from_utf8(out.stdout)
        .unwrap()
        .trim()
        .parse()
        .unwrap()
}

#[test]
fn statement_and_value_matches_select_the_right_arm() {
    let source = "
fnc a(Option<int> v): int { match v over on Some(x) -> { return x; } on None -> { return -1; } end }
fnc b(Option<int> v): int { return match v over on None -> -1, on Some(x) -> x end; }
fnc c(int x): int { return match checked(x) over on Ok(v) -> v + 1, on Err(e) -> e - 1 end; }
fnc d(int x): int { match checked(x) over on Err(e) -> { return e; } on Ok(_) -> { return 7; } end }
fnc e(int x): int { return match half(x) over on Some(v) -> v, on _ -> 50 end; }
fnc f(int x): int { return match half(x) over on Some(v) when v > 3 -> 1, on Some(v) -> v, on None -> 9 end; }
pub fnc main(): int {
  if a(half(8)) != 4 || a(half(7)) != -1 do return 1; fi
  if b(half(8)) != 4 || b(half(7)) != -1 do return 2; fi
  if c(5) != 6 || c(-5) != -6 do return 3; fi
  if d(5) != 7 || d(-5) != -5 do return 4; fi
  if e(4) != 2 || e(5) != 50 do return 5; fi
  if f(8) != 1 || f(4) != 2 || f(1) != 9 do return 6; fi
  return 42;
}";
    assert_eq!(run(source), 42);
}

#[test]
fn the_subject_runs_once() {
    let source = "
pub fnc main(): int {
  val c = new Counter();
  let int sum = 0;
  match c.next() over on Some(v) -> { set sum <- sum + v; } on None -> { return 1; } end
  set sum <- sum + match c.next() over on None -> 100, on Some(v) -> v end;
  return c.calls * 10 + sum;
}";
    assert_eq!(run(source), 23);
}

#[test]
fn a_borrowed_value_can_be_matched_again_and_returned() {
    let source = "
fnc either(Option<int> left, Option<int> right): Option<int> {
  match left over on Some(v) -> { return Some(v); } on None -> { return right; } end
}
fnc keep(Result<bool, String> value): Result<bool, String> { return value; }
pub fnc main(): int {
  val Option<int> value = half(6);
  let int sum = 0;
  match value over on Some(v) -> { set sum <- v; match value over on Some(w) -> { set sum <- sum + w; } on None -> { return 6; } end } on None -> { return 1; } end
  match value over on Some(v) -> { set sum <- sum + v; } on None -> { return 2; } end
  val Option<int> none = half(1);
  val int first = match either(none, value) over on Some(v) -> v, on None -> -1 end;
  val int again = match either(value, none) over on Some(v) -> v, on None -> -1 end;
  val Result<bool, String> bad = keep(Err(\"x\"));
  match bad over on Ok(v) -> { return 3; } on Err(e) -> { if e != \"x\" do return 4; fi } end
  match bad over on Ok(v) -> { return 5; } on Err(e) -> { set sum <- sum + 100; } end
  return sum + first + again;
}";
    assert_eq!(run(source), 3 + 3 + 3 + 100 + 3 + 3);
}

#[test]
fn incomplete_or_mistyped_matches_are_rejected() {
    for (body, message) in [
        (
            "match half(1) over on Some(v) -> { return v; } end return 0;",
            "E_EXHAUSTIVE",
        ),
        (
            "match checked(1) over on Ok(v) -> { return v; } end return 0;",
            "E_EXHAUSTIVE",
        ),
        (
            "return match half(1) over on Some(v) when v > 1 -> v, on None -> 0 end;",
            "E_EXHAUSTIVE",
        ),
        (
            "return match half(1) over on None -> 1, on None -> 0 end;",
            "E_DUPLICATE",
        ),
        (
            "return match half(1) over on Ok(v) -> v, on Err(e) -> e end;",
            "unknown variant Ok",
        ),
        (
            "return match checked(1) over on Some(v) -> v, on None -> 0 end;",
            "unknown variant Some",
        ),
        (
            "return match half(1) over on Some -> 1, on None -> 0 end;",
            "malformed payload",
        ),
        (
            "return match half(1) over on Some(v) -> v, on None(v) -> v end;",
            "malformed payload",
        ),
        (
            "return match half(1) over on 1 -> 1, on _ -> 0 end;",
            "names a variant",
        ),
        (
            "return match half(1) over on _ -> 1, on None -> 0 end;",
            "must come last",
        ),
        (
            "return match half(1) over on Some(v) -> v, on None -> 0, on _ -> 1 end;",
            "can never run",
        ),
        (
            "return match half(1) over on Some(v) -> v, on None -> true end;",
            "type mismatch",
        ),
        (
            "match half(1) over on Some(v) -> { } on None -> { } end return v;",
            "unbound name v",
        ),
        // An owned payload cannot be copied out of a value that is still held.
        (
            "val Option<Counter> held = Some(new Counter()); return match held over on Some(c) -> 1, on None -> 0 end;",
            "requires int, bool, String or enum payloads",
        ),
    ] {
        let error = compile(&format!("pub fnc main(): int {{ {body} }}")).expect_err(body);
        assert!(
            error.contains("E_NOMINAL_SOURCE") && error.contains(message),
            "{body}\n{error}"
        );
    }
}
