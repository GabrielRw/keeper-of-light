# Spike S1 — local inference on the M4

See `REPORT.md` for results and the recommendation.

Run it (models live in `../../models/`, fetched by `./download_models.sh`):

```sh
cargo build --release                      # ~50 s clean on the M4 (builds llama.cpp + Metal)
./target/release/s1-inference chat  ../../models/Qwen3.5-4B-Q4_K_M.gguf "Bonjour, présente-toi." 200
./target/release/s1-inference embed ../../models/bge-m3-Q8_0.gguf          # EN/FR cosine matrix
./target/release/s1-inference embed-bench ../../models/bge-m3-Q8_0.gguf 128 256 1
S1_NCTX=8192 S1_LLAMA_LOGS=1 ./target/release/s1-inference chat ...   # bigger ctx + llama.cpp logs/memory breakdown
./run_bench.sh Qwen3.5-4B-Q4_K_M.gguf       # llama-bench + Rust runs on prompts/*.txt -> results/<model>/
./sidecar_uds_test.sh                       # fallback check: llama-server on a Unix socket
```
