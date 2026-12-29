#!/usr/bin/env bash
set -euo pipefail
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
cd "$root"
pkg=@org.project.math
for i in 1 2; do
    echo "pub fnc bump(int x): int { return x + $i; }" >dep.atto
    "$CC_ATTO" --emit-library pkg "$pkg" dep.atto "v$i"
    ar rcs "v$i.a" "v$i/library.o"
done
cmp v1/library.atto.h v2/library.atto.h
echo 'pub fnc bump(): int { return 42; }' >dep.atto
"$CC_ATTO" --emit-library pkg "$pkg" dep.atto bad
rm dep.atto
echo 'pub fnc main(): int { return bump(41); }' >app.atto
"$CC_ATTO" --use-header pkg:zed "$pkg" v1/library.atto.h app.atto app.o
nm -u app.o | grep '__atto_sc01_.*_bump$'
if cc -Wl,-z,text app.o bad/library.o -o wrong 2>err; then exit 1; fi
grep -q '__atto_sc01_.*_bump' err
for i in 1 2; do
    cc -Wl,-z,text app.o "v$i.a" -o app
    result=0
    ./app || result=$?
    test "$result" = "$((41+i))"
done
if "$CC_ATTO" --use-header pkg "$pkg" bad/library.atto.h app.atto refused.o 2>err; then exit 1; fi
grep call_arity err
test ! -e refused.o
