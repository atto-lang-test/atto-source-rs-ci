# Extension methods v1

Implements part of [atto-spec extension methods v1](https://github.com/atto-lang/atto-spec/pull/1076) (S-64).

```atto
extension mtd (int self) add_twice(int amount): int {
    return self + amount + amount;
}

pub fnc main(): int {
    return 20.add_twice(11); // 42
}
```

An extension is a static function with method-call syntax. `src/extension_methods.rs` rewrites the header into an ordinary `fnc` with a name that source code cannot spell. The checker looks for it only after the receiver's own members, then emits a direct call, so purity, escape and ownership checks treat it like any other function.

**Supported:** `int`, `bool` and `string` receivers, declared in the calling file or imported from a relative file.

An extension cannot take the name of a built-in member. For `string` that includes members this compiler does not lower yet, such as `split_literal`, so that adding one later cannot change what a program means.

## Imports

```atto
import extension is_even, add_twice as plus from "./ints.atto";
import namespace ints from "./ints.atto";

pub fnc main(): int {
    if 20.is_even() { return 20.plus(11); }
    return ints.add_twice(20, 11); // the receiver is the first argument
}
```

- An extension is active only in the file that declares it and in files that name it with `import extension`. A namespace import or a transitive import activates nothing.
- Extension names have their own table, so a function and an extension can share a local name.
- Two active extensions with the same receiver and name reject with `E_DUPLICATE`, even if neither is called.
- One file can export constants, functions and extensions, and one `import` statement can select all three. The browser's transitive project linker does not link constants yet, with or without extensions.
- Package mode (`--package`, `--package-root`) follows the same rules between the files of one package.
- The file linker merges files into one program, so it records each import against the importing file. The checker then looks up a call in the scope of the function that contains it.

## Rejected for now

| Form | Diagnostic |
| --- | --- |
| `import extension` from another package (`from pkg "..."`) | `E_UNSUPPORTED` or `E_SYNTAX` |
| `import extension` through the single-source API, which cannot load files | `E_UNSUPPORTED` |
| Other receiver types | `E_UNSUPPORTED` |
| Generic, generator, suspending or omittable-parameter extensions | `E_UNSUPPORTED` |
| Calls from inside an actor | `E_ISOLATION`, as for any file-level function |

`self` cannot be captured by a lambda in an extension body.

Fixtures are in `tests/fixtures/extension-methods-v1`. `cargo test --test extension_methods` checks diagnostics. `node tests/extension_methods_guest.mjs` and `node tests/extension_imports_guest.mjs <attoc> <atto_compiler.wasm>` run the accepted programs as real guests.
