#!/bin/sh
# Compile one synchronous .atto program to a native executable.
#   ATTO_NATIVE_RUNTIME=DIR scripts/compile-nominal-aot.sh COMPILER SOURCE OUTPUT
# DIR holds NativeRecordRegion.c (atto-source.llvm: src/main/cpp/oreslang/runtime).
# The program prints main's value. A checked guest failure exits 1.
set -eu
[ "$#" -eq 3 ] || { echo "usage: $0 COMPILER SOURCE OUTPUT" >&2; exit 2; }
runtime=${ATTO_NATIVE_RUNTIME:?set ATTO_NATIVE_RUNTIME to the native runtime directory}
[ -f "$runtime/NativeRecordRegion.c" ] || { echo "no NativeRecordRegion.c in $runtime" >&2; exit 2; }
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
"$1" emit-hosted-nominal-object-v1 "$2" > "$work/guest.o"
cat > "$work/host.c" <<'C'
#include <stdint.h>
#include <stdio.h>
extern int32_t oreslang_nominal_entry_v1(int64_t *);
int main(void) {
    int64_t value = 0;
    if (oreslang_nominal_entry_v1(&value) != 0) {
        fputs("guest failed\n", stderr);
        return 1;
    }
    printf("%lld\n", (long long)value);
    return 0;
}
C
# Text to code points lives in its own file in newer runtimes.
codec=$runtime/NativeStringArrayCodec.c
[ -f "$codec" ] || codec=
${CC:-cc} -O1 -pthread -I "$runtime/.." -I "$runtime/../.." "$work/host.c" "$work/guest.o" \
    "$runtime/NativeRecordRegion.c" "$runtime/NativeIntArrayRegion.c" \
    "$runtime/NativeStringRegion.c" ${codec:+"$codec"} -o "$3"
