"""Score a LongMemEval answer run (crates/bootstrap/examples/longmemeval_answers.rs).

    python3 evals/longmemeval/score_answers.py evals/longmemeval/runs/lme-answers-4b.json

Prints overall accuracy, accuracy by question type (abstention questions apart,
as in the paper), and accuracy split by whether retrieval gave the model every
answer session.
"""

import json
import sys
from collections import defaultdict


def main() -> int:
    run = json.load(open(sys.argv[1], encoding="utf-8"))
    qs = run["questions"]
    n = len(qs)
    acc = lambda rows: sum(r["correct"] for r in rows) / len(rows) if rows else float("nan")
    print(f"# LongMemEval-S answers ({n} questions)\n")
    print(f"Answers: {run['chat']}; judge: {run['judge']}; retrieval: {run['embedder']}, "
          f"top {run['top_sessions']} sessions, {run['evidence_chars']} characters of passages.\n")
    print(f"**Overall accuracy: {acc(qs):.3f}** ({sum(r['correct'] for r in qs)}/{n})\n")

    by_type = defaultdict(list)
    for r in qs:
        by_type["abstention" if r["abstention"] else r["type"]].append(r)
    print("| Type | n | Accuracy |\n| --- | ---: | ---: |")
    for t in sorted(by_type):
        print(f"| {t} | {len(by_type[t])} | {acc(by_type[t]):.3f} |")
    answerable = [r for r in qs if not r["abstention"]]
    full = [r for r in answerable if r["evidence_all"]]
    part = [r for r in answerable if r["evidence_any"] and not r["evidence_all"]]
    none = [r for r in answerable if not r["evidence_any"]]
    print("\n## Accuracy by what retrieval gave the model (answerable questions)\n")
    print("| Evidence in the top sessions | n | Accuracy |\n| --- | ---: | ---: |")
    for label, rows in (("all answer sessions", full), ("some", part), ("none", none)):
        print(f"| {label} | {len(rows)} | {acc(rows):.3f} |")
    secs = sum(r["seconds"] for r in qs) / n
    print(f"\nAbout {secs:.0f} s per question (indexing {sum(r['index_seconds'] for r in qs) / n:.0f} s, "
          f"answer {sum(r['answer_seconds'] for r in qs) / n:.0f} s).")
    return 0


if __name__ == "__main__":
    sys.exit(main())
