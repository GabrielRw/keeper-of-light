#!/bin/sh
# Fallback check: llama-server (Homebrew build) listening on a Unix domain socket instead of TCP.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
M="$HERE/../../models/${1:-Qwen3.5-4B-Q4_K_M.gguf}"
SOCK="${TMPDIR:-/tmp}/s1-llama.sock"
rm -f "$SOCK"
llama-server -m "$M" --host "$SOCK" -c 4096 -ngl 999 --no-webui > "$HERE/results/sidecar_server.log" 2>&1 &
PID=$!
for i in $(seq 1 60); do curl -s --unix-socket "$SOCK" http://x/health 2>/dev/null | grep -q ok && break; sleep 1; done
echo "--- socket:"; ls -l "$SOCK"
echo "--- TCP listeners owned by llama-server (expect none):"; lsof -nP -a -p $PID -iTCP 2>/dev/null || echo none
echo "--- /health:"; curl -s --unix-socket "$SOCK" http://x/health; echo
echo "--- streaming chat completion:"
curl -sN --unix-socket "$SOCK" http://x/v1/chat/completions -H 'Content-Type: application/json' \
  -d '{"messages":[{"role":"user","content":"Dis bonjour en une phrase."}],"stream":true,"max_tokens":40,"chat_template_kwargs":{"enable_thinking":false}}' | head -5
echo "--- non-streaming timings:"
curl -s --unix-socket "$SOCK" http://x/v1/chat/completions -H 'Content-Type: application/json' \
  -d '{"messages":[{"role":"user","content":"Dis bonjour en une phrase."}],"max_tokens":40,"chat_template_kwargs":{"enable_thinking":false}}' | python3 -c 'import json,sys; r=json.load(sys.stdin); print(r["choices"][0]["message"]["content"]); print(r.get("timings"))'
kill $PID; wait $PID 2>/dev/null; rm -f "$SOCK"
