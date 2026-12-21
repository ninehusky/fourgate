# 0002: pass extern-spec rlibs as well as rmetas under `-Fstd-extern-specs`

Draft for a human to send to flux-rs. Not sent.

## Failing example
A crate with a build script, checked with std extern specs on.

`Cargo.toml`
```toml
[package]
name = "buildrs"
version = "0.1.0"
edition = "2021"

[package.metadata.flux]
enabled = true
```
`build.rs`: `fn main() {}`
`src/lib.rs`: `pub fn f() {}`

```
$ FLUXFLAGS="-Fstd-extern-specs=true" RUSTFLAGS="-L dependency=$FLUX_SYSROOT" cargo flux
error: crate `flux_alloc` required to be available in rlib format, but was not found in this form
error: could not compile `buildrs` (build script) due to 1 previous error
```
(The `-L dependency=` lets rustc find `flux_core`'s own dependencies; without it the error is
`can't find crate for flux_core which flux_alloc depends on`, a separate issue.)

## Cause
`inject_std_extern_specs` (flux-driver/src/callbacks.rs) gives rustc only the `.rmeta` of each
extern-spec crate as an exact `--extern` path. A crate that links (a build script, a binary)
needs the `.rlib` too. `SysrootManifest::extern_args` already passes both, for the reason its doc
comment gives: cargo no longer embeds metadata in rlibs.

## Fix
`SysrootManifest::extern_specs` returns the `.rmeta` and, when present, the `.rlib`;
`inject_std_extern_specs` puts both in `ExternLocation::ExactPaths`. No checking code changes.

## Result
With the patch the example checks: `1 functions processed: 1 checked`.
Found on static-web-server (build script uses shadow-rs).
