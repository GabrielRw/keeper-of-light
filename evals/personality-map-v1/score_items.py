"""Item-level check of the personality map labels against the simulated truth.

    python3 -I score_items.py runs/labels-dev.json

Stop rules, set before any run (audit §4, docs/research/2026-12-personality-map-audit.md):
  - quote found in the entry: >= 95% of yes answers
  - item precision: >= 0.85 per item, else the item is dropped
  - false yes on entries without the behaviour: <= 5% per item
A trait with fewer than 2 surviving items per pole is not drawn.
"""

import json
import sys
from collections import defaultdict

QUOTE_MIN, PREC_MIN, FALSE_YES_MAX = 0.95, 0.85, 0.05


def main(path):
    run = json.load(open(path))
    rows = run["entries"]
    files = {"items-v1": "items.json", "items-v2": "items-v2.json"}
    items = json.load(open(files[run["items"]]))["items"]
    by_writer = defaultdict(list)
    for r in rows:
        by_writer[r["writer"]].append(r)
    groups = [("all", rows)] + sorted(by_writer.items())
    print(f"# {path}: {len(rows)} entries, labeller {run['labeler']}, items {run['items']}\n")
    yes = [a for r in rows for a in r["answers"].values() if a.get("yes")]
    found = sum(a["found"] for a in yes)
    print(f"Quotes found in their entry: {found}/{len(yes)} = {found / max(1, len(yes)):.3f} (pass >= {QUOTE_MIN})\n")
    print("| item | pole | truth | " + " | ".join(f"{g} prec / recall / false yes" for g, _ in groups) + " | verdict |")
    print("|---|---|---|" + "---|" * len(groups) + "---|")
    kept = defaultdict(int)
    for it in items:
        cells, ok = [], True
        for g, rs in groups:
            tp = sum(1 for r in rs if it["id"] in r["truth"] and r["answers"].get(it["id"], {}).get("yes"))
            fp = sum(1 for r in rs if it["id"] not in r["truth"] and r["answers"].get(it["id"], {}).get("yes"))
            pos = sum(1 for r in rs if it["id"] in r["truth"])
            neg = len(rs) - pos
            prec = tp / (tp + fp) if tp + fp else float("nan")
            rec = tp / pos if pos else float("nan")
            fy = fp / neg if neg else float("nan")
            cells.append(f"{prec:.2f} / {rec:.2f} / {fy:.3f}")
            if g == "all":
                ok = (tp + fp) > 0 and prec >= PREC_MIN and fy <= FALSE_YES_MAX
                truth_n = pos
        if ok:
            kept[(it["trait"], it["pole"])] += 1
        print(f"| {it['id']} | {it['trait'][:5]} {it['pole']} | {truth_n} | " + " | ".join(cells) + f" | {'keep' if ok else 'drop'} |")
    print("\n| trait | high items kept | low items kept | drawn? |\n|---|---|---|---|")
    for t in sorted({i["trait"] for i in items}):
        h, l = kept[(t, "high")], kept[(t, "low")]
        print(f"| {t} | {h} | {l} | {'yes' if h >= 2 and l >= 2 else 'no'} |")


if __name__ == "__main__":
    main(sys.argv[1])
