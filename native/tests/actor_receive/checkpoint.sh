#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cargo build --locked --bin oresc
compiler="${CARGO_TARGET_DIR:-target}/debug/oresc"
fixture=tests/fixtures/checkpoint_counter.atto
rustc --edition=2021 --crate-name codec --crate-type lib qualification/checkpoint_codec.rs -o "$work/libcodec.rlib"
for mutation in 's/suspends //' 's/checkpoint!/migrate!/' 's/self;/other;/' 's/return s.count;/checkpoint! self; return s.count;/' 's/critical-write/critical-read/' 's/checkpoint! self;//' 's/mail.value/mail.value + 1/' 's/return;/return; unexpected;/' ; do
    sed "$mutation" "$fixture" > "$work/bad.atto"
    for flag in --checkpoint-v1 --checkpoint-llvm-v1; do
        if "$compiler" "$flag" "$work/bad.atto" "$work/bad.o" 2>"$work/err"; then exit 1; fi
        grep -q E_CHECKPOINT "$work/err"
        test ! -e "$work/bad.o"
    done
done
reject() {
    if timeout 15 "$@" > "$work/rejected" 2>"$work/error"; then exit 1; else test "$?" = 1; fi
    test ! -s "$work/rejected"
    grep -q 'InvalidData\|unconfirmed checkpoint' "$work/error"
}
for sign in plus minus; do
    input="$work/$sign.atto"
    if [[ $sign = plus ]]; then cp "$fixture" "$input"; else sed 's/+ mail.value/- mail.value/' "$fixture" > "$input"; fi
    "$compiler" --checkpoint-v1 "$input" "$work/cranelift.o"
    "$compiler" --checkpoint-llvm-v1 "$input" "$work/actor.ll"
    clang -O2 -c "$work/actor.ll" -o "$work/llvm.o"
    for backend in cranelift llvm; do
        bin="$work/$sign-$backend"
        rustc --edition=2021 -D warnings tests/actor_receive/checkpoint.rs --extern codec="$work/libcodec.rlib" -C "link-arg=$work/$backend.o" -o "$bin"
        dir=$bin.data
        mkdir "$dir"
        timeout 15 "$bin" "$dir" seed > "$bin.log" && exit 1 || test "$?" = 73
        test ! -s "$bin.log"
        reject "$bin" "$dir" seed
        timeout 15 "$bin" "$dir" resume >> "$bin.log"
        timeout 15 "$bin" "$dir" verify >> "$bin.log"
        cat "$bin.log"
        mkdir "$dir/bad"
        cp "$dir/11-1-1.snapshot" "$dir/bad/11-2-2.snapshot"
        reject "$bin" "$dir/bad" verify
        printf x > "$dir/bad/11-1-1.snapshot"
        reject "$bin" "$dir/bad" resume
    done
    cmp "$work/$sign-cranelift.log" "$work/$sign-llvm.log"
    "$work/$sign-llvm" "$work/$sign-cranelift.data" verify
    "$work/$sign-cranelift" "$work/$sign-llvm.data" verify
done
reject "$work/minus-llvm" "$work/plus-cranelift.data" resume
