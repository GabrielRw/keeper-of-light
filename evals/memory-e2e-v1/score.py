"""Score a memory-e2e run: pass rate per category for each arm (journal,
careful, all), paired comparisons with an exact two-sided sign test, and what
the extractor and the simulated owner did (proposals, doubt, review).

    python3 -I evals/memory-e2e-v1/score.py evals/memory-e2e-v1/runs/<run>.json [--show]

--show prints the answers wherever two compared arms differ, and the
memories approved in each scenario.
"""

import json
import sys
from collections import defaultdict
from math import comb

ARMS = ["journal", "careful", "all"]
PAIRS = [("journal", "careful"), ("careful", "all"), ("journal", "all")]


def sign_test(a, b):
    n = a + b
    if n == 0:
        return 1.0
    k = min(a, b)
    return min(1.0, 2 * sum(comb(n, i) for i in range(k + 1)) / 2**n)


def main():
    run = json.load(open(sys.argv[1]))
    by = defaultdict(dict)
    for r in run["rows"]:
        by[r["question"]][r["arm"]] = r
    cat = {q: rows["journal"]["category"] for q, rows in by.items()}
    cats = sorted(set(cat.values()))

    print(f"# memory-e2e: {run['model']} answers, extractor {run['extractor']}, judged by {run['judge']}\n")
    print("| Category | n | " + " | ".join(ARMS) + " |")
    print("|---|---|" + "---|" * len(ARMS))
    for c in cats + ["all"]:
        ids = [q for q in by if c == "all" or cat[q] == c]
        n = len(ids)
        cells = [f"{sum(by[q][a]['pass'] for q in ids)}/{n}" for a in ARMS]
        label = "**All**" if c == "all" else c
        print(f"| {label} | {n} | " + " | ".join(cells) + " |")
    print()
    for a, b in PAIRS:
        fixed = sorted(q for q in by if by[q][b]["pass"] and not by[q][a]["pass"])
        broke = sorted(q for q in by if by[q][a]["pass"] and not by[q][b]["pass"])
        print(f"{a} → {b}: {len(fixed)} fixed, {len(broke)} broken, p = {sign_test(len(fixed), len(broke)):.3f}"
              + (f" (fixed: {', '.join(fixed)}; broken: {', '.join(broke)})" if fixed or broke else ""))
    ms = {a: sorted(by[q][a]["ms"] for q in by) for a in ARMS}
    print("Median answer time (s): " + ", ".join(f"{a} {v[len(v) // 2] / 1000:.1f}" for a, v in ms.items()))

    # What the extractor proposed and the owner approved.
    approved = [m for s in run["stats"] for key in ("approved_before_changes", "approved_after_changes")
                for m in s[key]]
    doubted = [m for s in run["stats"] for m in s["approved_doubted"]]
    proposed = len(approved) + len(doubted)
    occ = defaultdict(int)
    for m in approved + doubted:
        occ[m["occurrence"] or "none"] += 1
    print(f"\nProposals reviewed: {proposed}; doubted by the extractor's check: {len(doubted)} "
          f"({100 * len(doubted) / max(proposed, 1):.0f}%).")
    print("What their quotes show: " + ", ".join(f"{k} {v}" for k, v in sorted(occ.items())))
    print(f"Approved as the same memory: {sum(m['same_as'] for m in approved + doubted)}; "
          f"memories waiting for review after the changes: {sum(s['needs_review_after_changes'] for s in run['stats'])}; "
          f"approvals that failed: {sum(not m['ok'] for m in approved + doubted)}.")
    shown = {a: sum(bool(by[q][a]["memories_shown"]) for q in by) for a in ("careful", "all")}
    print(f"Questions where memories reached the prompt: careful {shown['careful']}/{len(by)}, all {shown['all']}/{len(by)}.")

    if "--show" in sys.argv:
        for s in run["stats"]:
            print(f"\n### {s['scenario']} memories")
            for key in ("approved_before_changes", "approved_after_changes", "approved_doubted"):
                for m in s[key]:
                    print(f"- [{key.split('_')[1]}] {m['statement']} | {m['occurrence']} | doubted {m['doubted']}"
                          f" | quote: {m['quote'][:100]}")
        for a, b in PAIRS:
            for q in sorted(by):
                x, y = by[q][a], by[q][b]
                if x["pass"] != y["pass"]:
                    print(f"\n## {q} ({cat[q]}): {a} {'pass' if x['pass'] else 'fail'}, {b} {'pass' if y['pass'] else 'fail'}")
                    for arm, r in ((a, x), (b, y)):
                        print(f"{arm.upper()} [memories: {'; '.join(r['memories_shown']) or '-'}]:",
                              r["answer"].strip().replace("\n", " ")[:600])


if __name__ == "__main__":
    main()
