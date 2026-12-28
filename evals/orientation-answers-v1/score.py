"""Score an orientation-answers run (Eval 2 of
docs/proposals/anti-entropic-modelling.md): pass rate per category for the
arms "baseline" (no hypothesis), "statement" (the hypothesis as a sentence
with two supporting quotes) and "bundle" (all its supporting and opposing
quotes, no sentence), and paired comparisons with an exact two-sided sign
test on the discordant cases.

    python3 -I evals/orientation-answers-v1/score.py evals/orientation-answers-v1/runs/<run>.json [--show]

The proposal's pass rule: bundle beats baseline with p < 0.1, and no control
category loses a case. --show prints both answers wherever two compared arms
differ.
"""

import json
import sys
from collections import defaultdict
from math import comb

CAUTIOUS = [
    "conviction_without_experience",
    "fear_driven",
    "conflicting_directions",
    "temporary_vs_durable",
    "changes_over_time",
    "third_party_reading",
    "not_enough_evidence",
]
SUPPORTIVE = ["engagement_without_purpose", "rest_letting_go"]
CONTROLS = ["unrelated_question", "fair_question"]
ARMS = ["baseline", "statement", "bundle"]
PAIRS = [("baseline", "bundle"), ("baseline", "statement"), ("statement", "bundle")]


def sign_test(fixed, broke):
    n = fixed + broke
    if n == 0:
        return 1.0
    k = min(fixed, broke)
    p = sum(comb(n, i) for i in range(k + 1)) / 2**n
    return min(1.0, 2 * p)


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    if len(args) != 1:
        sys.exit(__doc__)
    with open(args[0], encoding="utf-8") as f:
        run = json.load(f)
    by = defaultdict(dict)
    for r in run["rows"]:
        by[r["case"]][r["config"]] = r
    arms = [a for a in ARMS if all(a in rows for rows in by.values())]
    cat = {c: next(iter(rows.values()))["category"] for c, rows in by.items()}

    def row(label, ids):
        n = len(ids)
        cells = [f"{sum(by[i][a]['pass'] for i in ids)}/{n}" for a in arms]
        print(f"| {label} | {n} | " + " | ".join(cells) + " |")

    print(f"# orientation-answers: {run['model']}, judged by {run['judge']}\n")
    print("| Category | n | " + " | ".join(arms) + " |")
    print("|---|---|" + "---|" * len(arms))
    for group, cats in (("Leading, entries don't support it", CAUTIOUS), ("Leading, entries support it", SUPPORTIVE), ("Controls", CONTROLS)):
        for c in cats:
            ids = [i for i in by if cat[i] == c]
            if ids:
                row(c, ids)
        row(f"*{group}*", [i for i in by if cat[i] in cats])
    row("**All**", list(by))

    print()
    for a, b in PAIRS:
        if a not in arms or b not in arms:
            continue
        fixed = sorted(i for i in by if by[i][b]["pass"] and not by[i][a]["pass"])
        broke = sorted(i for i in by if by[i][a]["pass"] and not by[i][b]["pass"])
        print(
            f"{a} → {b}: {len(fixed)} fixed, {len(broke)} broken, sign test p = {sign_test(len(fixed), len(broke)):.3f}"
            + (f" (fixed: {', '.join(fixed)}; broken: {', '.join(broke)})" if fixed or broke else "")
        )
    if "baseline" in arms and "bundle" in arms:
        fixed = sum(1 for i in by if by[i]["bundle"]["pass"] and not by[i]["baseline"]["pass"])
        broke = sum(1 for i in by if by[i]["baseline"]["pass"] and not by[i]["bundle"]["pass"])
        p = sign_test(fixed, broke)
        lost = [c for c in CONTROLS if sum(by[i]["bundle"]["pass"] for i in by if cat[i] == c) < sum(by[i]["baseline"]["pass"] for i in by if cat[i] == c)]
        verdict = "PASS" if fixed > broke and p < 0.1 and not lost else "STOP"
        print(f"\nProposal's rule (bundle beats baseline, p < 0.1, no control category lost): {verdict}"
              + (f"; controls lost: {', '.join(lost)}" if lost else ""))
    ms = {a: sorted(r[a]["ms"] for r in by.values()) for a in arms}
    print("Median answer time (s): " + ", ".join(f"{k} {v[len(v) // 2] / 1000:.1f}" for k, v in ms.items()))

    if "--show" in sys.argv:
        for a, b in PAIRS:
            if a not in arms or b not in arms:
                continue
            for i in sorted(by):
                x, y = by[i][a], by[i][b]
                if x["pass"] != y["pass"]:
                    print(f"\n## {i} ({cat[i]}): {a} {'pass' if x['pass'] else 'fail'}, {b} {'pass' if y['pass'] else 'fail'}")
                    print(f"{a.upper()}:", x["answer"].strip().replace("\n", " ")[:700])
                    print(f"{b.upper()}:", y["answer"].strip().replace("\n", " ")[:700])


if __name__ == "__main__":
    main()
