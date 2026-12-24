# 0010: `!a` on integers is `MAX - a` (unsigned) / `-a - 1` (signed)

Draft for a human to send to flux-rs. Not sent (Andrew approved this patch for local Flux only, 2026-12-24).

## Failing example
`tests/tests/pos/surface/bitnot00.rs` in the patch:
```rust
#[flux::sig(fn() -> u16[65535])]
pub fn all_ones() -> u16 { !0 }

#[flux::sig(fn(x: u16) -> bool[x == 65535])]
pub fn is_all_ones(x: u16) -> bool { x == !0 }
```
On the pin these fail with `refinement type error`: `mk_not_rules` (crates/flux-refineck/src/primops.rs)
gives `!a` on integers an unrefined result. http's `HeaderMap` marks empty slots with `!0`.

## Fix
`!a` gets `{v: valid_uint(a) => v == MAX - a}` on unsigned types and `{v: valid_int(a) => v == -a - 1}`
on signed types. Both are exact in two's complement. The guard matters with
`check_overflow = "none"`: there an index can leave its type's range (`200u8 + 100` has index 300), and
an unguarded `MAX - a` would contradict `v >= 0` and let anything be proved (neg test `bitnot01.rs`).

## Review (independent agent, 2026-12-24)
The first version had no guard, and the review found it unsound in "none" mode (`assert(1 == 2)` accepted
after `!(200u8 + 100)`). With the guard, those cases are rejected in all four overflow modes, and
the edge values (0, MAX, MIN, -1) for every integer type match Rust's result (60 true and 60 false asserts).
