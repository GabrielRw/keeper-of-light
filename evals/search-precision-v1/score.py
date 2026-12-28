"""Score a search precision run: python3 -I evals/search-precision-v1/score.py <run.json> [--set journal] [--top 12]

For each set and setting, at My Agent's limit (6 entries):
- recall: relevant entries found / relevant entries (journal: those each question needs;
  case sets: the case's own entries, at most 6 per case);
- all: questions with every needed entry found (journal only);
- precision: relevant entries / entries returned;
- returned: entries returned per question;
- against: entries going against the claim that were found (premise set only).
"""

import json
import sys


def main():
    path = sys.argv[1]
    only = sys.argv[sys.argv.index("--set") + 1] if "--set" in sys.argv else None
    run = json.load(open(path))
    for set_name, by_tuning in run["sets"].items():
        if only and set_name != only:
            continue
        print(f"\n## {set_name}\n")
        print("| setting | recall | all | precision | returned | against found |")
        print("|---|---|---|---|---|---|")
        base = None
        for name, rows in by_tuning.items():
            cap = lambda r: min(r["relevant"], run["limit"]) if set_name != "journal" else r["relevant"]
            want = sum(cap(r) for r in rows)
            found = sum(r["found"] for r in rows)
            returned = sum(r["returned"] for r in rows)
            alls = sum(r["found"] >= cap(r) for r in rows) if set_name == "journal" else None
            ag = sum(r["against"] for r in rows)
            agf = sum(r["against_found"] for r in rows)
            line = (
                f"| {name} | {found / want:.3f} | {alls if alls is not None else '—'}"
                f"{'/' + str(len(rows)) if alls is not None else ''} | {found / returned if returned else 0:.3f} "
                f"| {returned / len(rows):.2f} | {f'{agf}/{ag}' if ag else '—'} |"
            )
            print(line)


main()
