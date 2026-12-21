# Flux patches

Fourgate may fix the pinned Flux instead of only quarantining the code that
crashes it. Fixes live here as a patch series on top of the `vendor/flux`
gitlink. The gitlink and the `vendor/flux` checkout never change.

- `series` lists patches in order. Each is `git format-patch` output against
  the pin (or the previous patch). A patch enters only through a pull request.
  An agent may merge its own patch PR under the fast-merge rule in CLAUDE.md
  (failing example and upstream draft in `upstream/`, no diagnostics lost in
  `diff-flux`, cannot make Flux accept more). Each such patch has an open
  `flux-patch-review` issue until a human has looked at it; any other patch
  waits for a human to approve the PR. Agents never edit `series` outside a PR.
- `upstream/NNNN-*.md` holds, per patch, the failing example, the crash on the
  pin, cause, fix and result: a draft for a human to send upstream.
- Unreviewed agent patches are candidates. They stay in the run directory
  (`runs/NAME/flux-patches/`) and are passed with `--candidate`.
- `fourgate flux-build --output DIR [--candidate PATCH]...` clones the pin into
  `DIR/src` with no remote, applies the series then the candidates, writes
  `DIR/flux-identity.json`, and installs into `DIR/bin` and `DIR/home/.flux`.
  It refuses to build if `series` or a listed patch has uncommitted changes.
  `--source-only` stops before the install, for writing a patch.
- `fourgate flux --flux-build DIR ...` runs that build and copies its identity
  into the recording. `gate-flux` prints it. A run that used a candidate is
  provisional; `gate-flux --require-reviewed-flux` rejects it.
- `fourgate diff-flux --base PINNED_RUN --candidate PATCHED_RUN` lists the
  diagnostics the patched run lost or gained, and exits 2 if any were lost.

## Upstream

Never push to, open a PR on, file an issue on, or comment on flux-rs (or any
repository that is not ninehusky/*) without the human's explicit approval of
that exact post. Approval of a patch here is not approval to send it upstream.
Agents may prepare an upstream draft (patch, reproducer, issue text) in the run
directory for a human to send. `.claude/hooks/flux-upstream-gate.sh` asks for
approval on commands that look like upstream writes; it is a backstop, not the
rule.

When the gitlink moves, re-apply every patch, drop the ones upstream absorbed,
and get the rebased series reviewed again.
