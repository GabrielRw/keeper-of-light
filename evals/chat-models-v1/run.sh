#!/usr/bin/env bash
# Every chat-model eval on one model file, for a like-for-like comparison.
#
#   evals/chat-models-v1/run.sh <models folder> <model.gguf> <short name> <runners folder>
#
# Runs one at a time (one GPU). A finished part is skipped, so an interrupted
# run resumes. Results go to evals/chat-models-v1/runs/<short name>/.
set -euo pipefail
models="$1"; file="$2"; name="$3"; bin="$4"
cd "$(dirname "$0")/../.."
out="evals/chat-models-v1/runs/$name"; mkdir -p "$out"
export CHAT_FILE="$file"
part() { # name, output file, command...
  local label="$1" target="$2"; shift 2
  [[ -s "$out/$target" ]] && { echo "$name $label: done before"; return; }
  local t=$SECONDS
  if "$@" > "$out/$label.log" 2>&1; then echo "$name $label: $((SECONDS - t)) s"
  else echo "$name $label: FAILED after $((SECONDS - t)) s"; tail -3 "$out/$label.log"; fi
}
to_file() { local f="$1"; shift; "$@" > "$f.tmp" && mv "$f.tmp" "$f"; }
part smoke smoke.txt to_file "$out/smoke.txt" "$bin/chat_smoke" "$models"
part injection injection.md to_file "$out/injection.md" "$bin/journal_eval" evals/journal-v1 "$models"
for v in v1 v2; do
  ARMS=checked MEMORY_SCOPES="evals/memory-answers-$v/scopes-literal.json" \
    part "answers-$v" "answers-$v.json" "$bin/memory_answers_eval" "evals/memory-answers-$v/cases.json" "$models" "$out/answers-$v.json"
done
ARMS=baseline part orientation orientation.json "$bin/memory_answers_eval" evals/orientation-answers-v1/cases.json "$models" "$out/orientation.json"
CHECK_MODELS="$file" part premise premise.json "$bin/premise_check_eval" evals/premise-check-v1/cases.json "$models" "$out/premise.json"
part extraction extraction.json "$bin/memory_eval" "$models" evals/journal-v1 "$out/extraction.json" --model "$file" --gender feminine
part e2e e2e.json "$bin/memory_e2e_eval" evals/memory-e2e-v1/scenarios.json "$models" "$out/e2e.json"
