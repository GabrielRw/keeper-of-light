"""Score the labels against a corrected truth: plan truth, except where the
plan and the reader disagreed, where an independent blind judge read the
entry and decided (runs/adjudicate/).

    python3 -I score_adjudicated.py runs/labels-dev2.json runs/adjudicate [more judged folders]

Several runs over the same entries can share judged cases: pass the same
folders for each run, so all of them are scored against the same truth.

The judge saw only the entry, the item and its "not enough" clause, never the
plan or the reader's answer. 100 cases where plan and reader agreed (50 both
yes, 50 both no) were mixed in, to measure how often the judge itself differs
from an uncontested answer. Same stop rules as score_items.py.
"""

import glob
import json
import os
import sys
from collections import Counter, defaultdict

PREC_MIN, FALSE_YES_MAX = 0.85, 0.05


def main(labels_path, adj_dirs):
    run = json.load(open(labels_path))
    rows = run["entries"]
    files = {"items-v1": "items.json", "items-v2": "items-v2.json"}
    items = json.load(open(files[run["items"]]))["items"]
    key, verdicts = {}, {}
    for d in adj_dirs:
        for k in json.load(open(os.path.join(d, "key.json"))):
            key[k["id"]] = k
        for f in sorted(glob.glob(os.path.join(d, "verdicts-*.json"))):
            for v in json.load(open(f)):
                verdicts[v["id"]] = v["verdict"] == "yes"
    missing = set(key) - set(verdicts)
    if missing:
        sys.exit(f"{len(missing)} cases have no verdict")

    judged = {(k["entry"], k["item"]): verdicts[cid] for cid, k in key.items()}
    unjudged = sum(1 for n, r in enumerate(rows) for i in items
                   if (i["id"] in r["truth"]) != r["answers"][i["id"]]["yes"] and (n, i["id"]) not in judged)
    if unjudged:
        sys.exit(f"{unjudged} disagreements of this run were never judged")
    print(f"# {labels_path} against corrected truth ({len(verdicts)} judged cases)\n")

    # Judge against uncontested answers.
    ctl = Counter()
    for cid, k in key.items():
        if k["kind"] in ("both_yes", "both_no"):
            ctl[(k["kind"], verdicts[cid])] += 1
    by, bn = ctl[("both_yes", True)], ctl[("both_no", False)]
    print(f"Judge on uncontested cases: agrees with both-yes {by}/{by + ctl[('both_yes', False)]}, "
          f"with both-no {bn}/{bn + ctl[('both_no', True)]}\n")

    # Who the judge sided with, per item.
    side = defaultdict(Counter)
    for cid, k in key.items():
        r = rows[k["entry"]]
        reader_yes = r["answers"][k["item"]].get("yes", False)
        if reader_yes == (k["item"] in r["truth"]):
            continue  # this run agrees with the plan here
        kind = "reader_yes_plan_no" if reader_yes else "plan_yes_reader_no"
        side[k["item"]][(kind, "judge_yes" if verdicts[cid] else "judge_no")] += 1

    print("| item | reader yes, plan no: judge yes (writer added) / no (reader wrong) "
          "| plan yes, reader no: judge yes (reader missed) / no (writer left out) |")
    print("|---|---|---|")
    for it in items:
        s = side[it["id"]]
        print(f"| {it['id']} | {s[('reader_yes_plan_no', 'judge_yes')]} / {s[('reader_yes_plan_no', 'judge_no')]} "
              f"| {s[('plan_yes_reader_no', 'judge_yes')]} / {s[('plan_yes_reader_no', 'judge_no')]} |")

    print("\n| item | pole | corrected truth | prec / recall / false yes | verdict |\n|---|---|---|---|---|")
    kept = defaultdict(int)
    for it in items:
        tp = fp = pos = 0
        for ei, r in enumerate(rows):
            truth = judged.get((ei, it["id"]), it["id"] in r["truth"])
            yes = r["answers"].get(it["id"], {}).get("yes", False)
            pos += truth
            tp += truth and yes
            fp += (not truth) and yes
        neg = len(rows) - pos
        prec = tp / (tp + fp) if tp + fp else float("nan")
        rec = tp / pos if pos else float("nan")
        fy = fp / neg if neg else float("nan")
        ok = (tp + fp) > 0 and prec >= PREC_MIN and fy <= FALSE_YES_MAX
        kept[(it["trait"], it["pole"])] += ok
        print(f"| {it['id']} | {it['trait'][:5]} {it['pole']} | {pos} | {prec:.2f} / {rec:.2f} / {fy:.3f} "
              f"| {'keep' if ok else 'drop'} |")

    print("\n| trait | high items kept | low items kept | drawn? |\n|---|---|---|---|")
    for t in sorted({i["trait"] for i in items}):
        h, lo = kept[(t, "high")], kept[(t, "low")]
        print(f"| {t} | {h} | {lo} | {'yes' if h >= 2 and lo >= 2 else 'no'} |")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2:])
