# fourgate

Use one agent. Start with stages/get-flux-running.md when given a target repo.
Ask for a target path if none is supplied. Claude drives the pipeline; the
fourgate CLI captures commands and runs deterministic binary analysis. It does
not launch agents. See stages/measure-panics.md for the measurement stage.

Pipeline:
1. Get Flux running — set up the checker on the codebase and save a repeatable command.
2. Check coverage — confirm every body/closure is checked or explicitly exempted.
3. Prove panic freedom — work through the proof obligations.

Only the first proof step is implemented here; binary measurement is separate.
Flux repair can be needed throughout;
these steps are not a one-time pass through the codebase.
For the crash-repair loop and its issue ledger, use `/address-ices RUN`
(`.claude/skills/address-ices/SKILL.md`). The older
`.agents/skills/repair-flux-interruptions/SKILL.md` documents isolation mechanics
and the full multi-crash repair workflow.

Write short. Separate observations verified by running commands from inferences.
Write remotely only to ninehusky/*; never push or comment upstream. Print and
confirm the target before git pushes or GitHub writes. Never merge PRs, except a
Flux-patch PR that meets the fast-merge rule below.

Do not modify vendor/flux or its gitlink, and do not substitute an installed Flux.
Flux fixes are patches on top of the pin: candidates in a run directory, reviewed
ones in flux-patches/series, built in isolation by `fourgate flux-build`. Patches
reach the series only through a PR (`.claude/skills/patch-flux/SKILL.md`).
Fast-merge rule (Andrew, 2026-12-21): the agent may merge its own patch PR when
each patch has a failing example and an upstream draft in flux-patches/upstream/,
`diff-flux` on the target loses no diagnostics, and the patch cannot make Flux
accept more. Each merged patch gets a GitHub issue labeled `flux-patch-review`,
assigned to Andrew, which stays open until he has looked at it. A patch that could
make Flux accept more still waits for his approval.
Never push, open PRs or issues, or comment on flux-rs or any non-ninehusky repo
without the human's explicit approval of that exact post; prepare drafts instead. Preserve user edits and avoid recording secrets.

Use Claude Code's native JSONL transcript for agent history. No custom task event
log or periodic summary is required. Keep exact Flux invocations and full compiler
stdout/stderr separately with `fourgate record`; transcript tool output can be
truncated. See stages/get-flux-running.md for evidence and transcript storage.

ICEs may occur at any stage; never count diagnostics from a rustc panic as complete
results. Trust decisions are explicit and revisitable; getting Flux running does
not establish trust or coverage.
