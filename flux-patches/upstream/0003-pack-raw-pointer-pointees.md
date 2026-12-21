# 0003: pack raw-pointer pointees at join points

Draft for a human to send to flux-rs. Not sent.

## Failing example
Not yet reduced below a real crate. Reproducer: unmodified http v1.6.0 (crates.io), default mode.
```
$ cargo flux check --only-check def:try_append2      # in http-1.6.0 with [package.metadata.flux] enabled = true
error: internal compiler error: crates/flux-refineck/src/type_env.rs:508:21: unexpected type with free vars
thread 'rustc' panicked at crates/flux-refineck/src/type_env.rs:508:21
```
Also `HeaderMap::try_insert2` and `IterMut::next_unsafe` (the latter with
`#[flux::opts(allow_raw_deref = "ok")]`). With the bug message extended to print the type, the
offending types are `*raw [Pos][a16]` (a `RawPtrMetadata` from `self.indices.len()` /
indexing on a `Box<[Pos]>`) and `*mut Bucket { .., value: T[a8], .. }` (a `RawPtr`), at loop
heads in the `insert_phase_one!` and iterator code.

Reduction attempts so far (a struct with `Box<[Pos]>`, a probe loop with labeled breaks and `?`)
do not hit this crash; one of them hits a different one, `place_ty.rs:348` "loc not found",
tracked separately.

## Cause
`BasicBlockEnvShape::pack_bty` (flux-refineck/src/type_env.rs) packs the pointee of `Ref`,
`Slice` and `Array`, but lists `RawPtr` and `RawPtrMetadata` with the leaf types and calls
`tracked_span_bug!` when they mention a variable local to the block.

## Fix
Pack the pointee of `RawPtr` and `RawPtrMetadata` the same way as `Ref`. Free indices in the
pointee become an existential with an inferred predicate. Packing only forgets facts.

## Result
All three functions are checked. `fourgate diff-flux` on http 1.6 (no-panic mode): 0 diagnostics
lost, 25 gained (from the now-checked bodies).
