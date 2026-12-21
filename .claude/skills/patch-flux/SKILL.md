---
name: patch-flux
description: Write, test and record a candidate patch to the pinned Flux that fixes one isolated Flux crash, for human review. Used from /address-ices.
disable-model-invocation: true
argument-hint: "[run-directory] [crash-issue-id]"
---

# Input

Run directory and crash issue: `$ARGUMENTS`. The crash must already have a
signature and reproduction from `/address-ices`. Read `CLAUDE.md` and
[flux-patches/README.md](../../../flux-patches/README.md) first.

A candidate patch is unreviewed. Runs that use it are provisional until a human
approves the patch into `flux-patches/series`. Never send anything to flux-rs;
an upstream draft stays in the run directory for a human.

# What a patch may do

Allowed:
- Implement a missing case faithfully, e.g. the inverse of an existing lowering
  or a variant a `match` forgot. Cite the code it mirrors.
- Turn the panic into an ordinary error on the offending body. That body is then
  unproved, exactly like a trusted one, and needs its own follow-up issue.

Not allowed: skipping or accepting a body, obligation or constraint the pin would
check; catching and discarding panics; weakening subtyping, unfolding or solver
queries to avoid a crash; changing defaults or flags. If the only fix you can see
changes what Flux accepts, stop: quarantine instead, or mark `NeedsHuman` with
the proposed fix described, not applied.

Budget: about two hours or three failed fix hypotheses per signature. Then fall
back to quarantine if a narrow trust works, otherwise `NeedsHuman`.

# Steps

Keep everything under `RUN/`: builds in `RUN/flux-builds/`, patches in
`RUN/flux-patches/`. Never edit `vendor/flux`, its gitlink, `~/.flux`, or the
cargo-flux on PATH.

1. Reduce the crashing body to a small standalone crate or file. Confirm the
   pinned Flux crashes on it with the same panic location and message. Record
   the run. This is the patch's negative control.
2. `fourgate flux-build --output RUN/flux-builds/NAME-src --source-only`, with
   any retained candidates passed again with `--candidate` in their order. Edit
   `RUN/flux-builds/NAME-src/src`. Add the reproducer as a Flux test under
   `tests/tests/pos/`, and a test under `tests/tests/neg/` showing the code
   around the fix is still checked (an error the pin would also report there).
3. In that tree run `cargo x test FILTER` for the new tests. If the change is in
   checking, inference, or constraint generation (`flux-refineck`, `flux-infer`,
   `flux-middle`), run the full `cargo x test`. Save the logs under `RUN/`.
   A test failure the pin does not also have rejects the patch.
4. Commit with a message that states the signature, the cause, and why the fix
   is faithful, then `git format-patch -1 -o RUN/flux-patches/`.
5. `fourgate flux-build --output RUN/flux-builds/NAME --candidate PATCH`
   (retained candidates first). Check `flux-identity.json`.
6. Rerun the target's original invocation, with all retained exemptions, as
   `fourgate flux --flux-build RUN/flux-builds/NAME --repo ... --output RUN/ATTEMPT -- ARGS`.
   The pinned recording with the crash is the negative arm; this is the
   positive arm. Run `fourgate gate-flux --input RUN/ATTEMPT` and
   `fourgate diff-flux --base PINNED_ATTEMPT --candidate RUN/ATTEMPT`.
   Explain every lost diagnostic in the review issue. A loss you cannot explain
   rejects the patch. A new crash further on is progress, not a failure.
7. Write `RUN/flux-patches/NAME.upstream.md`: signature, reproducer, patch,
   test results. It is a draft for a human. Do not post it anywhere.

# Ledger

- File a review follow-up with status `needs_human`: the patch path and sha256
  (from `flux-identity.json`), the crash issue, what the patch changes and why
  it does not make Flux accept more, test logs, both arms, the `diff-flux`
  output, and whether it touches checking code. The decision needed: approve
  into `flux-patches/series`, or reject.
- Then resolve the crash: "Bypassed by candidate Flux patch PATCH (unreviewed);
  results provisional; review tracked in issue-N."
- Keep using the patched build as the baseline for later crashes. Every later
  run passes the same candidates, in order.
- Open a pull request on ninehusky/fourgate that adds the patch file, its
  `series` line and `flux-patches/upstream/NNNN-*.md` (failing example, pin
  crash, cause, fix, result), and links the evidence. If the patch meets the
  fast-merge rule in CLAUDE.md, open a `flux-patch-review` issue for it,
  assigned to the human, then merge once CI is green. Otherwise never merge.
- After the PR merges: rebuild without `--candidate`, rerun the broad
  invocation, pass `gate-flux --require-reviewed-flux`, and close the review
  issue. If they reject it: reopen the crash and quarantine or mark `NeedsHuman`.
