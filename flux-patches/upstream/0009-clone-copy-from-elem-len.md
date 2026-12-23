# 0009: integer/bool/char `Clone` returns the value; `vec![x; n]` has length n

Draft for a human to send to flux-rs. Not sent (Andrew approved these specs for local Flux only, 2026-12-23).

## Failing example
`tests/tests/with_deps/pos/extern_specs/flux_core_clone_copy00.rs` in the patch:
```rust
#[refined_by(len: int)]
#[invariant(len <= 15)]
#[derive(Clone)]
pub struct Inline { data: [u8; 15], #[field(u8[len])] len: u8 }

#[spec(fn(u8[@x]) -> u8[x])]
pub fn clone_u8(x: u8) -> u8 { x.clone() }

#[spec(fn(usize[@n]) -> Vec<u8>[n])]
pub fn zeros(n: usize) -> Vec<u8> { vec![0; n] }
```
On the pin all of these fail with `refinement type error` (4 errors): the derived `Clone` cannot
re-establish the invariant, and `vec![0; n]` has no length.

## Cause
There is no spec for `Clone` on primitive `Copy` types, and none for `alloc::vec::from_elem`,
which `vec![elem; n]` expands to.

## Fix
- `lib/flux-core/src/clone.rs`: for u8..u128, usize, i8..i128, isize, bool, char, an extern impl spec
  `fn(&T[@x]) -> T[x]` with `cloned(old, new) = old == new`. core implements these as `*self`.
  Floats are left out (NaN != NaN).
- `lib/flux-alloc/src/vec/mod.rs`: `fn(T, usize[@n]) -> Vec<T>[n]` for `std::vec::from_elem`. Every
  `SpecFromElem` impl returns n elements or panics. No `#[no_panic]`: it panics on capacity overflow.

The negative test checks that the specs give nothing beyond the exact value and length.

## Review (independent agent, 2026-12-23)
No unsoundness found: 23 false assertions (generic clone at u8, `&u8`, `Option<u8>`, arrays,
derived Clone, `vec![]`, list `vec![..]`, `Vec::with_capacity`, element values, ZSTs) are rejected
with the patch, as without it. In no-panic mode `vec![0; n]` is still reported as may-panic.
