"""Score a memory-answers run: pass rate per category for each answer prompt
in the run ("old", "new", and "meta"/"shows" when present: memory-research
experiment 2; "checked" when present: ADR 0019 phase 2), and paired comparisons of each prompt against the one before
it (cases fixed / broken, with an exact two-sided sign test on the
discordant pairs).

    python3 -I evals/memory-answers-v1/score.py evals/memory-answers-v1/runs/<run>.json [--show]

--show prints both answers for every case where two compared prompts differ.
"""

import json
import sys
from collections import defaultdict
from math import comb

CATEGORIES = ["memory_only", "superseded", "overgeneral", "interpretation", "agree", "irrelevant_memory"]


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
    cat = {c: rows["new"]["category"] for c, rows in by.items()}

    configs = [c for c in ("old", "new", "meta", "shows", "checked", "quotes") if all(c in rows for rows in by.values())]
    pairs = list(zip(configs, configs[1:]))
    if "meta" in configs:
        pairs.append(("old", "meta"))
    if "shows" in configs:
        pairs = [p for p in pairs if p != ("meta", "shows")] + [("new", "shows"), ("shows", "meta")]
    if "checked" in configs:
        # ADR 0019 phase 2: the verifier's marks against the prompt without them.
        pairs = [p for p in pairs if p[1] != "checked"] + [("new", "checked")]
    if "quotes" in configs:
        pairs = [p for p in pairs if p[1] != "quotes"] + [("new", "quotes")]

    print(f"# memory-answers: {run['model']}, judged by {run['judge']}\n")
    print("| Category | n | " + " | ".join(configs) + " |")
    print("|---|---|" + "---|" * len(configs))
    for c in CATEGORIES + ["all"]:
        ids = [i for i in by if c == "all" or cat[i] == c]
        if not ids:
            continue
        n = len(ids)
        label = "**All**" if c == "all" else c
        cells = [f"{sum(by[i][cfg]['pass'] for i in ids)}/{n}" for cfg in configs]
        print(f"| {label} | {n} | " + " | ".join(cells) + " |")

    print()
    for a, b in pairs:
        fixed = [i for i in by if by[i][b]["pass"] and not by[i][a]["pass"]]
        broke = [i for i in by if by[i][a]["pass"] and not by[i][b]["pass"]]
        print(f"{a} → {b}: {len(fixed)} fixed, {len(broke)} broken, "
              f"sign test p = {sign_test(len(fixed), len(broke)):.3f}"
              + (f" (fixed: {', '.join(sorted(fixed))}; broken: {', '.join(sorted(broke))})" if fixed or broke else ""))
    ms = {cfg: sorted(r[cfg]["ms"] for r in by.values()) for cfg in configs}
    print("Median answer time (s): " + ", ".join(f"{k} {v[len(v) // 2] / 1000:.1f}" for k, v in ms.items()))

    if "--show" in sys.argv:
        for a, b in pairs:
            for i in sorted(by):
                x, y = by[i][a], by[i][b]
                if x["pass"] != y["pass"]:
                    print(f"\n## {i} ({cat[i]}): {a} {'pass' if x['pass'] else 'fail'}, "
                          f"{b} {'pass' if y['pass'] else 'fail'}")
                    if y.get("labels"):
                        print("LABELS:", json.dumps(y["labels"], ensure_ascii=False))
                    print(f"{a.upper()}:", x["answer"].strip().replace("\n", " ")[:600])
                    print(f"{b.upper()}:", y["answer"].strip().replace("\n", " ")[:600])


if __name__ == "__main__":
    main()
