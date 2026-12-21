# 0007: folding a mutable pointer folds its pointee

Draft for a human to send to flux-rs. Not sent.

## Failing example
`tests/tests/pos/surface/box_unfold_through_mut_borrow_join.rs` in the patch:
```rust
pub struct M { n: usize, indices: Box<[u16]> }

fn take(_: &mut [u16]) {}

impl M {
    pub fn f(&mut self) {
        'outer: for _ in 0..self.n {
            loop {
                if self.n == 7 {
                    break;
                } else {
                    self.n = self.indices.len();
                    continue 'outer;
                }
            }
            take(&mut self.indices);
        }
    }
}
```
```
error: internal compiler error: crates/flux-refineck/src/type_env.rs:610:18: unexpected types: `Box<[u16][a2]>` - `ptr(box, a4)`
```

## Cause
Ghost MIR for the `take` path:
```
_24 = &mut ((*_1).1: Box<[u16]>);
unfold(*_24);
_23 = &mut (*(*_24));
...
-> bb2 { fold(_24); ... }
```
The fold/unfold analysis records the unfold under `_24` and folds `_24` before the loop head.
The type env gives `_24` the type `ptr(mut, path)` and unfolds the box at `path` itself, but
`fold` treats `ptr(mut, _)` as a leaf. So the field stays `ptr(box, _)` on this edge, while the
`len()` edge folds `(*_1).1` back to `Box<[u16]>`, and `join_ty` has no case for the pair.

## Fix
In `place_ty::fold`, for `ptr(mut, path)` also fold the place at `path`, when the path can be
reached without unfolding (`PlacesTree::can_reach`). If a prefix is already folded there is nothing
under it to fold. Without that guard, `pos/enums/issue-294.rs`, `pos/enums/list00.rs` and
`pos/surface/issue-332.rs` hit "cannot unfold in `NoUnfold` mode".
A fold only packs types, so it gives Flux less information, never more. But it changes the shapes
that reach join points, so it needs a reviewer who knows the fold/unfold analysis.

Found on http 0.2.12 and 1.6.0, `HeaderMap::rebuild`.
