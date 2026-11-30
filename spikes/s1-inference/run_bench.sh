#!/bin/sh
# Usage: ./run_bench.sh <model-file-name-in-models-dir>
# Runs llama-bench (Homebrew llama.cpp) + the Rust binary on the French prompts.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
M="$HERE/../../models/$1"
OUT="$HERE/results/${1%.gguf}"
BIN="$HERE/target/release/s1-inference"
mkdir -p "$OUT"
echo "== llama-bench $1"
llama-bench -m "$M" -p 512 -n 128 -r 3 -o md > "$OUT/llama-bench.md" 2> "$OUT/llama-bench.err"
cat "$OUT/llama-bench.md"
for p in fr_journal_summary fr_rewrite fr_reasoning en_short; do
  echo "== rust chat $p"
  S1_NCTX=8192 S1_LLAMA_LOGS=1 /usr/bin/time -l "$BIN" chat "$M" "$(cat "$HERE/prompts/$p.txt")" 400 \
     > "$OUT/chat_$p.txt" 2> "$OUT/chat_$p.err"
  grep -E "RESULT|maximum resident|peak memory footprint" "$OUT/chat_$p.err"
done
grep -E "memory_breakdown|MTL0|Host" "$OUT/chat_fr_journal_summary.err" | tail -6
