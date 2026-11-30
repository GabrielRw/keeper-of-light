#!/usr/bin/env python3
"""Summarize a LongMemEval retrieval run (crates/bootstrap/examples/longmemeval_retrieval.rs).

    python3 evals/longmemeval/score_retrieval.py evals/longmemeval/runs/lme-retrieval-s100.json

Session-level metrics, averaged per question: recall_any@k (an answer session
in the top k), recall_all@k (every answer session in the top k), MRR.
Prints Markdown. Standard library only.
"""

import json
import sys
from collections import defaultdict

MODES = ("keyword", "meaning", "fused", "fused_p1", "fused_p8", "fused_sim0", "fused_kw0")


def main() -> int:
    run = json.load(open(sys.argv[1], encoding="utf-8"))
    qs = run["questions"]
    n = len(qs)
    print(f"# LongMemEval-S retrieval ({n} questions, {run['embedder']})\n")
    idx = sum(q["index_seconds"] for q in qs) / n
    chunks = sum(q["chunks"] for q in qs) / n
    print(f"{run['total_seconds'] / 60:.0f} min in all; per question {chunks:.0f} chunks indexed in {idx:.0f} s on average.\n")

    def avg(rows, mode, key):
        return sum(float(r[mode][key]) for r in rows) / len(rows)

    print("| Mode | any@1 | any@5 | any@10 | all@5 | all@10 | MRR |\n| --- | ---: | ---: | ---: | ---: | ---: | ---: |")
    # Fixed modes first, then the fusion grid (kw<weight>_sim<floor>[_k<k>]).
    for m in [m for m in MODES if m in qs[0]] + sorted(k for k in qs[0] if k.startswith("kw")):
        print(f"| {m} | " + " | ".join(f"{avg(qs, m, k):.2f}" for k in ("any@1", "any@5", "any@10", "all@5", "all@10", "rr")) + " |")

    by_type = defaultdict(list)
    for q in qs:
        by_type[q["type"]].append(q)
    print("\n## Fused search by question type\n")
    print("| Type | n | any@5 | all@5 | all@10 | MRR |\n| --- | ---: | ---: | ---: | ---: | ---: |")
    for t in sorted(by_type):
        rows = by_type[t]
        print(f"| {t} | {len(rows)} | " + " | ".join(f"{avg(rows, 'fused', k):.2f}" for k in ("any@5", "all@5", "all@10", "rr")) + " |")

    misses = [q for q in qs if not q["fused"]["any@10"]]
    print(f"\n## Fused search found no answer session in the top 10 ({len(misses)})\n")
    for q in misses:
        print(f"- {q['question_id']} ({q['type']}): keyword any@10 {q['keyword']['any@10']}, meaning any@10 {q['meaning']['any@10']}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
