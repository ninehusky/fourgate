# 0006: fold through raw pointers like references

Draft for a human to send to flux-rs. Not sent.

## Failing example
`tests/tests/pos/surface/raw_ptr_fold_through_field.rs` in the patch (25 lines; needs
`allow_raw_deref`). The essential shape: a raw pointer reached through a field of `&mut self`,
dereferenced on one branch and then again after the join.
```rust
#[flux::opts(allow_raw_deref = "ok")]
pub fn next_unsafe(&mut self) -> Option<*mut T> {
    if self.cursor.is_none() {
        if (self.entry + 1) >= unsafe { &*self.map }.entries.len() { return None; }
        self.entry += 1;
        self.cursor = Some(0);
    }
    let entry = unsafe { &mut (&mut (*self.map).entries)[self.entry] };
    Some(&mut entry.value as *mut _)
}
```
```
error: internal compiler error: crates/flux-refineck/src/type_env/place_ty.rs:666:17: cannot update through pointer
```

## Cause
A ghost `Fold` of a place behind the raw pointer calls `LookupResult::fold`, which writes the
folded type back with `Updater`. `Updater::deref` handles `Box` and references but treats a
raw pointer like `Ptr` and hits `tracked_span_bug!`.

## Fix
Rebuild `RawPtr(fold_ty(pointee), mutbl)`, as the `Ref` case does. Only folds can reach this
case: `lookup_inner` sets `is_strg = false` after a raw-pointer deref, so assignments and moves
never strong-update through it, and `Path`s carry field projections only. A non-strong fold of
an unfolded struct returns its original type, so the write-back adds no information.
Test: `tests/tests/pos/surface/raw_ptr_fold_through_field.rs` (crashes before, passes after).

Found on http 0.2.12, `header::map::IterMut::next_unsafe`.
