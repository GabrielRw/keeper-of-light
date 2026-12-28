# Chat models v1

Would the app be better with a Mistral model (Ministral 3, 3B or 8B) than with Qwen3.5-4B? Results: [RESULTS.md](RESULTS.md).

- `run.sh <models folder> <model.gguf> <short name> <runners folder>` runs every chat-model eval on one model file, one at a time. Finished parts are skipped, so a stopped run resumes. The runners are the release examples `chat_smoke`, `journal_eval`, `memory_answers_eval`, `premise_check_eval`, `memory_eval` and `memory_e2e_eval`, copied to one folder.
- `CHAT_FILE=<model.gguf>` makes a runner answer with that file instead of the app's model.
- `rules/*.json` are wording changes to the answer prompt, tried with `RULES_DIR=... ARMS=<name>` in `memory_answers_eval`. `mistral-final` is meant for the app's optional Ministral 3 8B, which is not in this repository yet.
- `heldout/` holds 40 new questions (fictional, half French), the plan fixed before running them, and fingerprints of both.

Models (Q4_K_M, not in the repository): `unsloth/Ministral-3-3B-Instruct-2512-GGUF` at 7564922f, 2.1 GB, and `unsloth/Ministral-3-8B-Instruct-2512-GGUF` at 3731507e, 5.2 GB.

All journals, people and questions here are fictional.

**What you can reproduce from this repository:** not everything yet. The new questions, the wording, every model's answers and the scores are here. The runner changes (`CHAT_FILE`, `RULES_DIR`) and the older question sets (answers from memory, orientation, claim check, whole memory process) come with the next update of the app's code.
