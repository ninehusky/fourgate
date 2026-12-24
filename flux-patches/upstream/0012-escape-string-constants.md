# 0012: escape string constants sent to fixpoint

Draft for a human to send to flux-rs. Not sent (Andrew left merging into local Flux to Claude, 2026-12-24).

## Failing example
```rust
use flux_alloc::string::mk_string;
#[spec(fn() -> bool[true])]
pub fn str_eq() -> bool {
    mk_string("A") == mk_string(r"\x41") // false at run time; Flux on the pin accepts it
}
```
`crates/flux-infer/src/fixpoint_encoding.rs` printed `SymStr` as `"\"{}\""` without escaping, so the
solver read the backslash in the 4-character string `\x41` as an escape for `A`. Literals containing `"`
or `\u{..}` made fixpoint fail to parse.

## Fix
Write `\`, `"` and ASCII control characters as `\xNN`; print other characters as they are. Tests:
`tests/tests/{pos,neg}/surface/str_escape00.rs`.

## Review (independent agent, 2026-12-24)
No unsoundness: 28 distinct literal pairs stay distinct and 7 equal pairs stay equal (hidden behind an
identity function so the solver sees them). Two pre-existing issues remain: literals above U+2FFFF crash
fixpoint (SMT-LIB limit), and string literals inside specs (`str["\\"]`) are not unescaped, so they
denote their raw source text.
