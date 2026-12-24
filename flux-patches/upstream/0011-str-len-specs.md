# 0011: `str::len` and `str::as_bytes` agree on a byte length

Draft for a human to send to flux-rs. Not sent (Andrew approved for local Flux only, 2026-12-24).
Depends on 0012: without it, string literals with backslashes make these specs unsound.

## Failing example
`tests/tests/with_deps/pos/extern_specs/flux_core_str_len00.rs`:
```rust
#[no_panic]
pub fn strip_prefix_len(path: &str, other: &[u8]) -> usize {
    if other.len() < path.len() { return 0; }
    let rest = &other[path.len()..];
    rest.len()
}
```
On the pin, `path.len()` is an arbitrary usize at each call, so the slice is reported out of bounds.

## Fix
New `lib/flux-core/src/str.rs`: an uninterpreted `byte_len(s: str) -> int`, with
`len: fn(&str[@s]) -> usize[byte_len(s)]` and `as_bytes: fn(&str[@s]) -> &[u8][byte_len(s)]`, both
`#[no_panic]`. The built-in `str_len` is deliberately not used: it is the solver's character count, not
the UTF-8 byte count (neg test: `"é".len() == 1` is rejected).

## Review (independent agent, 2026-12-24)
Found that string literals reach the solver unescaped (`r"\x41"` read as `"A"`), so with these specs a
panicking `#[no_panic]` index verified. Fixed by 0012. No issue with String or `&mut str` methods (none
have specs that change the string).
