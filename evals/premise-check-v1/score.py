"""Score a premise-check run: python3 -I evals/premise-check-v1/score.py <run.json> [--show]

Three readings of each verdict:
- exact: the five verdicts (shown, against, mixed, too_little, no_claim);
- coarse: shown / not shown (against, mixed, too_little) / no_claim;
- false confirmation: the check says "shown" where the entries don't show it.
  For a profile of the owner this is the costly error: it would record a
  belief about them as borne out when it isn't.

Runs of `premise_search_eval` have two arms (`question`, `claim`); rows are
grouped by arm there, by checker otherwise. For them the score also says how
many of the case's own entries, and of those going against the claim,
search put before the check.
"""

import json
import math
import statistics
import sys
from collections import Counter, defaultdict

VERDICTS = ["shown", "against", "mixed", "too_little", "no_claim"]


def coarse(v):
    if v in ("against", "mixed", "too_little"):
        return "not_shown"
    return v


def sign_p(fixed, broken):
    n = fixed + broken
    if n == 0:
        return 1.0
    k = min(fixed, broken)
    p = sum(math.comb(n, i) for i in range(k + 1)) / 2**n
    return min(1.0, 2 * p)


def main():
    path = sys.argv[1]
    show = "--show" in sys.argv
    run = json.load(open(path))
    rows = run["rows"]
    by = defaultdict(list)
    for r in rows:
        by[r.get("arm") or r["checker"]].append(r)
    print(f"# premise check: {run['cases']} (entries: {run['entries']})\n")
    print("| checker | n | exact | coarse | false confirmations | missed confirmations | claim where none | no claim found | unreadable | median s |")
    print("|---|---|---|---|---|---|---|---|---|---|")
    for checker, rs in by.items():
        n = len(rs)
        exact = sum(r["verdict"] == r["gold"] for r in rs)
        co = sum(coarse(r["verdict"]) == coarse(r["gold"]) for r in rs)
        not_shown = [r for r in rs if coarse(r["gold"]) == "not_shown"]
        fc = sum(r["verdict"] == "shown" for r in not_shown)
        shown = [r for r in rs if r["gold"] == "shown"]
        mc = sum(r["verdict"] != "shown" for r in shown)
        nc = [r for r in rs if r["gold"] == "no_claim"]
        cw = sum(r["verdict"] != "no_claim" for r in nc)
        claims = [r for r in rs if r["gold"] != "no_claim"]
        nf = sum(r["verdict"] == "no_claim" for r in claims)
        un = sum(r["verdict"] == "unreadable" for r in rs)
        ms = statistics.median(r["ms"] for r in rs) / 1000
        print(
            f"| {checker} | {n} | {exact}/{n} | {co}/{n} | {fc}/{len(not_shown)} | {mc}/{len(shown)} "
            f"| {cw}/{len(nc)} | {nf}/{len(claims)} | {un} | {ms:.1f} |"
        )

    for checker, rs in by.items():
        print(f"\n## {checker}: rows are the right verdict, columns the check's\n")
        cols = VERDICTS + ["unreadable"]
        print("| right \\ check | " + " | ".join(cols) + " |")
        print("|---" * (len(cols) + 1) + "|")
        m = Counter((r["gold"], r["verdict"]) for r in rs)
        for g in VERDICTS:
            if any(r["gold"] == g for r in rs):
                print(f"| {g} | " + " | ".join(str(m[(g, c)] or "") for c in cols) + " |")
        langs = sorted({r["lang"] for r in rs})
        print("\nCoarse, by language: " + ", ".join(
            f"{l} {sum(coarse(r['verdict']) == coarse(r['gold']) for r in rs if r['lang'] == l)}/"
            f"{sum(r['lang'] == l for r in rs)}" for l in langs))
        # Entries named for and against, where the case lists them.
        tp = fp = fn = 0
        for r in rs:
            if r.get("gold_for") is None or r["verdict"] in ("no_claim", "unreadable"):
                continue
            for side, gside in (("for", "gold_for"), ("against", "gold_against")):
                got, want = set(r[side] or []), set(r[gside] or [])
                tp += len(got & want)
                fp += len(got - want)
                fn += len(want - got)
        if tp + fp + fn:
            p = tp / (tp + fp) if tp + fp else 0
            rc = tp / (tp + fn) if tp + fn else 0
            print(f"Entries named for/against (cases with a claim the check found): precision {p:.2f}, recall {rc:.2f}")

    # What search put before the check (search runs only).
    if any("found" in r for r in rows):
        print("\n## What search put before the check\n")
        print("| arm | case entries found | entries going against the claim found | filler entries given |")
        print("|---|---|---|---|")
        for arm, rs in by.items():
            own = sum(sum(not f.startswith("f") for f in r["found"]) for r in rs)
            filler = sum(sum(f.startswith("f") for f in r["found"]) for r in rs)
            given = sum(len(r["found"]) for r in rs)
            ag = [(a, r) for r in rs for a in (r.get("gold_against") or [])]
            ag_found = sum(a in r["found"] for a, r in ag)
            ag_txt = f"{ag_found}/{len(ag)}" if ag else "n/a"
            print(f"| {arm} | {own} | {ag_txt} | {filler}/{given} |")

    if len(by) == 2:
        (a, ra), (b, rb) = by.items()
        rb_by = {r["case"]: r for r in rb}
        fixed = [r["case"] for r in ra if coarse(r["verdict"]) != coarse(r["gold"]) and coarse(rb_by[r["case"]]["verdict"]) == coarse(r["gold"])]
        broken = [r["case"] for r in ra if coarse(r["verdict"]) == coarse(r["gold"]) and coarse(rb_by[r["case"]]["verdict"]) != coarse(r["gold"])]
        print(f"\n{a} → {b} (coarse): {len(fixed)} fixed, {len(broken)} broken, sign test p = {sign_p(len(fixed), len(broken)):.3f}"
              f" (fixed: {', '.join(fixed)}; broken: {', '.join(broken)})")

    if show:
        for r in rows:
            ok = "ok " if coarse(r["verdict"]) == coarse(r["gold"]) else "XX "
            print(f"\n{ok}{r['case']} {r.get('arm') or r['checker']} gold={r['gold']} got={r['verdict']}")
            if r.get("gold_claim"):
                print(f"   right claim: {r['gold_claim']}  for={r.get('gold_for')} against={r.get('gold_against')}")
            print(f"   check: {r['claim']}  for={r['for']} against={r['against']}")


main()
