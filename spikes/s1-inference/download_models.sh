#!/bin/sh
# Downloads the S1 candidate models (non-gated HF repos, no login) into ../../models
set -e
DEST="$(cd "$(dirname "$0")/../.." && pwd)/models"
mkdir -p "$DEST"
dl() { # repo file
  if [ -f "$DEST/$2" ]; then echo "skip $2"; return; fi
  echo "get $1/$2"
  curl -fL --retry 3 -C - -o "$DEST/$2.part" "https://huggingface.co/$1/resolve/main/$2"
  mv "$DEST/$2.part" "$DEST/$2"
}
dl Qwen/Qwen3-Embedding-0.6B-GGUF Qwen3-Embedding-0.6B-Q8_0.gguf
dl gpustack/bge-m3-GGUF          bge-m3-Q8_0.gguf
dl unsloth/Qwen3.5-4B-GGUF       Qwen3.5-4B-Q4_K_M.gguf
dl unsloth/gemma-4-E4B-it-GGUF   gemma-4-E4B-it-Q4_K_M.gguf
dl unsloth/Qwen3.5-9B-GGUF       Qwen3.5-9B-Q4_K_M.gguf
echo ALL_DONE
