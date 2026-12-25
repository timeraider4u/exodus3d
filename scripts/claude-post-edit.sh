#!/usr/bin/env bash
# Claude Code PostToolUse hook (see .claude/settings.json): after Claude
# writes or edits a file, formats it if it is Rust and reports back to
# Claude if it has more than 400 lines (the rule scripts/check-file-size.sh
# enforces in CI). It reads the hook's JSON on stdin and never fails the
# edit: problems are only reported.
set -uo pipefail

export PATH="$HOME/.cargo/bin:$PATH"
root="$(cd "$(dirname "$0")/.." && pwd)"
file="$(jq -r '.tool_input.file_path // .tool_response.filePath // empty')"
[[ -n "$file" && -f "$file" ]] || exit 0
case "$file" in
    "$root"/*) ;;
    *) exit 0 ;; # not in this repository
esac

notes=()
if [[ "$file" == *.rs ]]; then
    if ! out="$(rustfmt --config-path "$root/rustfmt.toml" "$file" 2>&1)"; then
        notes+=("rustfmt could not format $file: $out")
    fi
fi

relative="${file#"$root"/}"
case "$relative" in
    docs/spec/* | Cargo.lock | */Cargo.lock) ;;
    *)
        lines=$(wc -l <"$file")
        if (( lines > 400 )) && ! grep -qx "$relative *#.*" "$root/scripts/file-size-allowlist.txt" 2>/dev/null; then
            notes+=("$relative has $lines lines; files may have at most 400 (scripts/check-file-size.sh fails CI). Split it where that keeps related code together.")
        fi
        ;;
esac

if (( ${#notes[@]} > 0 )); then
    message="$(printf '%s\n' "${notes[@]}")"
    jq -n --arg m "$message" \
        '{hookSpecificOutput: {hookEventName: "PostToolUse", additionalContext: $m}}'
fi
exit 0
