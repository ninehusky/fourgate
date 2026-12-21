# 0004: leave assoc refts of builtin impls abstract

Draft for a human to send to flux-rs. Not sent.

## Failing example
With flux-core's extern specs loaded (`-Fstd-extern-specs=true`, or the self-contained test in
the patch, which declares the same `Clone::cloned` assoc reft):
```rust
#[derive(Clone)]
pub struct R<T> {
    head: (u8, u8),
    body: T,
}
```
```
error: internal compiler error: crates/flux-middle/src/builtin_assoc_refts.rs:164:13: invalid builtin assoc reft FluxId { parent: DefId(2:3826 ~ core[adca]::clone::Clone), name: "cloned" }
```

## Cause
The derived `clone` calls `<(u8, u8) as Clone>::clone`. flux-core's extern spec for `Clone`
declares `fn cloned(old: Self, new: Self) -> bool { true }`. Normalizing that alias selects the
compiler's builtin `Clone` impl for tuples, and `normalize_assoc_reft` then asks
`builtin_assoc_reft_body`, which only knows `Sized::{size_of, align_of}` and `FnOnce::no_panic`,
and hits `bug!` for anything else.

## Fix
Return `None`, which the caller already handles by leaving the alias unnormalized (the path used
when a layout is too generic). An abstract alias gives Flux less information, never more.
Tests: `tests/tests/pos/surface/derive_clone_builtin_impl.rs` (crashes before, passes after) and
`tests/tests/neg/surface/derive_clone_builtin_impl.rs` (neighbouring code still checked).

Found on http 1.6 (`#[derive(Clone)]` on `Request` and `Response`).
