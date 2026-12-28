# Held-out test: decided before running (2026-12-27)

- Questions: `cases.json` (fingerprint in `SHA256`), written by an agent that was not told the models or their mistakes. Not read while writing the instructions.
- Instructions: `../rules/mistral-final.json` is the main version, `mistral-a.json` a second look. Both were tuned on the old questions only.
- Main comparison: Qwen 4B with the app's instructions against Mistral 8B with `mistral-final`, case by case (sign test).
- Also: Qwen 4B with `mistral-final`, to see whether the instructions help it too, and Mistral 8B with the app's instructions.
- Judge: Qwen 9B. Every case where the main two differ is read by hand; the instructions are not changed afterwards.
