#!/bin/sh
# PreToolUse hook: anything that could post to upstream Flux needs a human.
# It asks the person to approve; it never approves on its own. This is a
# backstop for the rule in CLAUDE.md, not a complete filter.
input=$(cat)
lower=$(printf '%s' "$input" | tr '[:upper:]' '[:lower:]')

# Writes: a push, a PR/issue/comment/release/fork, or a mutating API call.
writes='git( +-[a-z] +[^ ]+)* +push|gh +(pr|issue|release|repo +fork|gist)|gh +api.*(-x|--method) *(post|put|patch|delete)|gh +api.*(^| )(-f|-f|--field|--raw-field|--input) |curl .*(-x|--request) *(post|put|patch|delete)|create_pull_request|create_issue|add_issue_comment|add_comment|create_or_update_file|push_files|merge_pull_request|fork_repository|create_branch|update_pull_request|update_issue'
# Upstream targets: flux-rs on GitHub, or a checkout whose remote is upstream.
upstream='flux-rs|vendor/flux'

if printf '%s' "$lower" | grep -Eq "$upstream" && printf '%s' "$lower" | grep -Eq "$writes"; then
  cat <<'JSON'
{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"ask","permissionDecisionReason":"This may post to upstream Flux (flux-rs). Fourgate never posts upstream without a human's explicit approval of this exact action; see flux-patches/README.md."}}
JSON
fi
exit 0
