#!/usr/bin/env python3
"""Blind hand grading shared by every run.

    python3 evals/journal-v1/grade_pool.py todo runs/a.json runs/b.json > todo.md
    python3 evals/journal-v1/grade_pool.py add grades.tsv

`todo` lists each (entry, statement, quote) not yet in runs/grades-pool.json,
shuffled within each entry and without saying which run proposed it.
`add` reads lines "<id>\\t<o|t|w>" (ids from the todo list) into the pool.
`seed` copies the per-run grades files into the pool (done once).
`anchor make` freezes 60 pool items (stratified by grade) in anchor.json;
`anchor list` prints them for a grader (shuffled, grades hidden) and
`agree anchor grades.tsv` compares a grader's letters with the frozen ones.
`regrade run.json` lists every kept proposal of a run again (shuffled, old
grades hidden); `agree run.json grades.tsv` compares the new grades with the
pool: agreement and Cohen's kappa.
"""

import json
import random
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
POOL = HERE / "runs" / "grades-pool.json"
TODO = HERE / "runs" / ".grade-todo.json"
ANCHOR = HERE / "anchor.json"


def key(entry, p):
    return f"{entry}|{p['statement'].strip()}|{p['quote'].strip()}"


def load_pool():
    if POOL.exists():
        return json.loads(POOL.read_text(encoding="utf-8"))
    return {
        "about": "Hand grades keyed by entry|statement|quote, graded blind to the run "
        "(o = accurate and worth keeping, t = true but trivial, w = wrong). Graded by Claude; the owner may regrade.",
        "grades": {},
    }


def save_pool(pool):
    pool["grades"] = dict(sorted(pool["grades"].items()))
    POOL.write_text(json.dumps(pool, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")


def main():
    cmd, *args = sys.argv[1:]
    pool = load_pool()
    if cmd == "seed":
        for path in args:
            run = json.loads(Path(path).read_text(encoding="utf-8"))
            grades = json.loads(Path(path).with_suffix(".grades.json").read_text(encoding="utf-8"))["grades"]
            for r in run["entries"]:
                kept = [p for p in r["proposals"] if p["kept"]]
                for p, m in zip(kept, grades[r["entry"]]):
                    pool["grades"].setdefault(key(r["entry"], p), m)
        save_pool(pool)
        print(f"{len(pool['grades'])} graded statements in the pool")
    elif cmd == "todo":
        entries = {e["id"]: e for e in json.loads((HERE / "entries.json").read_text(encoding="utf-8"))}
        todo = {}
        for path in args:
            run = json.loads(Path(path).read_text(encoding="utf-8"))
            for r in run["entries"]:
                for p in r["proposals"]:
                    if p["kept"] and key(r["entry"], p) not in pool["grades"]:
                        todo.setdefault(r["entry"], {})[key(r["entry"], p)] = p
        ids = {}
        rng = random.Random(0)
        n = 0
        for eid in sorted(todo):
            items = list(todo[eid].items())
            rng.shuffle(items)
            print(f"\n## {eid}\n{entries[eid]['text']}\n")
            for k, p in items:
                n += 1
                ids[str(n)] = k
                print(f"{n}. {p['statement']} «{p['quote']}»")
        TODO.write_text(json.dumps(ids, ensure_ascii=False), encoding="utf-8")
        print(f"\n{n} to grade", file=sys.stderr)
    elif cmd == "anchor" and args[0] == "make":
        rng = random.Random(42)
        by_grade = {"o": [], "t": [], "w": []}
        for k, m in sorted(pool["grades"].items()):
            by_grade[m].append(k)
        picked = []
        for m, n in (("o", 26), ("t", 14), ("w", 20)):
            picked += [(k, m) for k in rng.sample(by_grade[m], n)]
        rng.shuffle(picked)
        ANCHOR.write_text(json.dumps({
            "about": "Frozen anchor set: regrade these in every grading batch (and by a second grader). "
            "A batch is comparable only if Cohen's kappa against these grades is at least 0.7.",
            "items": [{"key": k, "grade": m} for k, m in picked],
        }, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
        print(f"{len(picked)} anchor items")
    elif cmd == "anchor" and args[0] == "list":
        entries = {e["id"]: e for e in json.loads((HERE / "entries.json").read_text(encoding="utf-8"))}
        items = json.loads(ANCHOR.read_text(encoding="utf-8"))["items"]
        ids = {}
        by_entry = {}
        for it in items:
            by_entry.setdefault(it["key"].split("|")[0], []).append(it["key"])
        n = 0
        for eid in sorted(by_entry):
            print(f"\n## {eid}\n{entries[eid]['text']}\n")
            for k in by_entry[eid]:
                n += 1
                ids[str(n)] = k
                _, statement, quote = k.split("|", 2)
                print(f"{n}. {statement} «{quote}»")
        TODO.write_text(json.dumps(ids, ensure_ascii=False), encoding="utf-8")
    elif cmd == "regrade":
        entries = {e["id"]: e for e in json.loads((HERE / "entries.json").read_text(encoding="utf-8"))}
        run = json.loads(Path(args[0]).read_text(encoding="utf-8"))
        ids, n = {}, 0
        rng = random.Random(1)
        for r in run["entries"]:
            items = list({key(r["entry"], p): p for p in r["proposals"] if p["kept"]}.items())
            if not items:
                continue
            rng.shuffle(items)
            print(f"\n## {r['entry']}\n{entries[r['entry']]['text']}\n")
            for k, p in items:
                n += 1
                ids[str(n)] = k
                print(f"{n}. {p['statement']} «{p['quote']}»")
        TODO.write_text(json.dumps(ids, ensure_ascii=False), encoding="utf-8")
        print(f"\n{n} to regrade", file=sys.stderr)
    elif cmd == "agree":
        ids = json.loads(TODO.read_text(encoding="utf-8"))
        reference = pool["grades"]
        if args[0] == "anchor":
            reference = {it["key"]: it["grade"] for it in json.loads(ANCHOR.read_text(encoding="utf-8"))["items"]}
        pairs = []
        for line in Path(args[1]).read_text(encoding="utf-8").splitlines():
            if line.strip():
                n, mark = line.split()
                pairs.append((reference[ids[n]], mark))
        labels = "otw"
        total = len(pairs)
        agree = sum(a == b for a, b in pairs)
        pa = {l: sum(a == l for a, _ in pairs) / total for l in labels}
        pb = {l: sum(b == l for _, b in pairs) / total for l in labels}
        pe = sum(pa[l] * pb[l] for l in labels)
        kappa = (agree / total - pe) / (1 - pe)
        print(f"{total} items, agreement {agree / total:.0%}, kappa {kappa:.2f}")
        for l in labels:
            print(f"  {l}: old {sum(a == l for a, _ in pairs)}, new {sum(b == l for _, b in pairs)}")
        for a in labels:
            print("  old " + a + " → new " + " ".join(f"{b}:{sum(x == a and y == b for x, y in pairs)}" for b in labels))
    elif cmd == "add":
        ids = json.loads(TODO.read_text(encoding="utf-8"))
        added = 0
        for line in Path(args[0]).read_text(encoding="utf-8").splitlines():
            if not line.strip():
                continue
            n, mark = line.split()
            assert mark in ("o", "t", "w"), line
            pool["grades"][ids[n]] = mark
            added += 1
        save_pool(pool)
        print(f"added {added}; {len(pool['grades'])} in the pool")
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
