# 0005: primop rule for `bool ^ bool`

Draft for a human to send to flux-rs. Not sent.

## Failing example
```rust
pub fn xor(a: bool, b: bool) -> bool {
    a ^ b
}
```
```
error: internal compiler error: crates/flux-refineck/src/primops.rs:90:32: no primop rule for BitXor using [(bool, a0), (bool, a1)]
```

## Cause
`mk_bit_and_rules` and `mk_bit_or_rules` have a `bool` case; `mk_bit_xor_rules` only has the
integral case, so `^` on bools finds no rule.

## Fix
Add `fn(a: bool, b: bool) -> bool`: an unrefined result, which over-approximates the value and
cannot let Flux prove more than before. Upstream may prefer the precise
`bool[E::ne(a, b)]` (the same expression `!=` on bools uses); that is a one-word change but it
adds a fact, so it is left for the reviewer.
Tests: `tests/tests/pos/surface/bool_xor.rs` (crashes before, passes after) and
`tests/tests/neg/surface/bool_xor.rs` (the result is not known to be `a != b`).

Found on http 0.2.12, `uri::authority::Authority::parse` (`if start_bracket ^ end_bracket`).
