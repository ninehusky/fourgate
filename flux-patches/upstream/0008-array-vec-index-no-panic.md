# 0008: `#[no_panic]` on array and Vec indexing specs

Draft for a human to send to flux-rs. Not sent (Andrew, 2026-12-23: local Flux only for now).

## Failing example
`tests/tests/with_deps/pos/extern_specs/flux_core_no_panic_index00.rs` in the patch:
```rust
#[no_panic]
pub fn array_prefix(a: &[u8; 4]) -> &[u8] { &a[..2] }

#[no_panic]
#[spec(fn(&Vec<u8>[@n], usize{i: i < n}) -> u8)]
pub fn vec_get(v: &Vec<u8>, i: usize) -> u8 { v[i] }
```
On the pin both report `call to ...::index may panic: MightPanic(Transitive)` even though the
`in_bounds` precondition is proved.

## Cause
`lib/flux-core/src/slice/index.rs` marks slice `Index`/`IndexMut` `#[no_panic]` under
`in_bounds`. The array specs (`lib/flux-core/src/array/mod.rs`) and Vec specs
(`lib/flux-alloc/src/vec/mod.rs`) carry the same precondition but not the attribute, although std
implements both by calling slice indexing (`self as &[T]`, `&**self`).

## Fix
Add `#[no_panic]` to the four specs. The negative test checks that out-of-bounds indices and
index types with no `in_bounds` definition (`0..=4`) are still rejected.

## Review (independent agent, 2026-12-23)
No program found where the patch makes Flux accept an index that can panic. Two existing
holes, already reachable through slice indexing, become reachable through `v[i]` and `a[r]` too:
a `&mut` passed to a local closure does not invalidate the refinement of what it points to, and a
write through a raw pointer to a local does not either. Both are Flux issues outside these specs.
