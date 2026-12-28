"""Build blind cases for the judge: every plan/reader disagreement not judged
yet, plus 50 agreed yes and 50 agreed no as controls, shuffled.

    python3 -I make_cases.py runs/labels-dev2-per-trait.json runs/adjudicate-per-trait 4 runs/adjudicate

Writes key.json (never shown to a judge) and cases-<n>.json into the second
argument. Later arguments are folders already judged, on the same entries.
"""

import json
import os
import random
import sys


def main(labels_path, out_dir, batches, judged_dirs):
    run = json.load(open(labels_path))
    rows = run["entries"]
    files = {"items-v1": "items.json", "items-v2": "items-v2.json"}
    items = {i["id"]: i for i in json.load(open(files[run["items"]]))["items"]}
    judged = {(k["entry"], k["item"]) for d in judged_dirs for k in json.load(open(os.path.join(d, "key.json")))}
    pools = {"disagree": [], "both_yes": [], "both_no": []}
    for n, r in enumerate(rows):
        for item in items:
            plan, reader = item in r["truth"], r["answers"][item]["yes"]
            kind = "disagree" if plan != reader else ("both_yes" if plan else "both_no")
            if (n, item) not in judged:
                pools[kind].append((n, item, kind))
    rng = random.Random(20261222)
    cases = pools["disagree"] + rng.sample(pools["both_yes"], 50) + rng.sample(pools["both_no"], 50)
    rng.shuffle(cases)
    os.makedirs(out_dir)  # refuses to overwrite cases a judge may have seen
    key, blind = [], []
    for c, (n, item, kind) in enumerate(cases):
        cid = f"p{c:04d}"
        key.append({"id": cid, "entry": n, "item": item, "kind": kind})
        blind.append({"id": cid, "entry": rows[n]["text"], "not_enough": items[item]["not"],
                      "question": f"Does the entry state that the writer {items[item]['text']}?"})
    json.dump(key, open(os.path.join(out_dir, "key.json"), "w"), indent=1)
    for b in range(batches):
        with open(os.path.join(out_dir, f"cases-{b}.json"), "w") as f:
            json.dump(blind[b::batches], f, ensure_ascii=False, indent=1)
    print(f"{len(pools['disagree'])} new disagreements + 100 controls in {batches} batches")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4:])
