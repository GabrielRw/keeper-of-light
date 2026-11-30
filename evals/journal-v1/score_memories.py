#!/usr/bin/env python3
"""Score a memory-extraction run against the gold memories (memories.json).

    python3 evals/journal-v1/score_memories.py evals/journal-v1/runs/memories-v3.json

If `<run>.grades.json` exists next to the run, its hand grades are used too:
one letter per proposal whose quote is verbatim, in order, including those
the check rejected (o = accurate and worth keeping, t = true but trivial,
w = wrong). Main measures count the proposals that pass the check, if any.

A proposal *matches* a gold memory when its quote overlaps one of the gold
evidence passages by at least half of the shorter of the two. Matching says the
proposal is grounded in the right passage; whether its statement is well
written is read by hand from the details section.

Checks on every kept proposal:
- misattribution: a trap fires (statement has a trap term but none of its names);
- wrong language: statement language differs from the entry's (fr/en entries);
- first person or "the user": the prompt forbids both.

Standard library only. Prints a Markdown report.
"""

from __future__ import annotations

import json
import re
import sys
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
LONG = 1400  # characters: the long entries with the key fact near the end
OVERLAP = 0.5

FR = set(
    "le la les de des du un une et est à au aux en pour pas que qui avec sur son sa ses ne se dans plus ce "
    "elle il d l qu s n j lui leur été fait veut pense trouve depuis chaque sans mais très".split()
)
EN = set(
    "the an and is to of in for with on not that his her their has was about at from be by it as after before "
    "than but or they them have had wants thinks finds since every without very this".split()
)
ACCENTS = set("àâçéèêëîïôûùüÿœ")
FIRST_PERSON = re.compile(r"^\s*(i\b|i'|i’|je\b|j'|j’|the user\b|l'utilisateur|l’utilisateur|my\b|mon\b|ma\b|mes\b)", re.I)


def language(text: str) -> str | None:
    low = text.lower()
    words = re.findall(r"[a-zàâçéèêëîïôûùüÿœ]+", low)
    fr = sum(w in FR for w in words) + sum(c in ACCENTS for c in low)
    en = sum(w in EN for w in words)
    if fr > en:
        return "fr"
    if en > fr:
        return "en"
    return None


def word(term: str) -> re.Pattern[str]:
    # Names match whole words; terms match as a word prefix ("extend" → "extended").
    return re.compile(r"(?<![\w])" + re.escape(term), re.I)


def has_name(statement: str, names: list[str]) -> bool:
    return any(re.search(r"(?<![\w])" + re.escape(n) + r"(?![\w])", statement, re.I) for n in names)


def overlap(a: tuple[int, int], b: tuple[int, int]) -> bool:
    inter = min(a[1], b[1]) - max(a[0], b[0])
    if inter <= 0:
        return False
    return inter / min(a[1] - a[0], b[1] - b[0]) >= OVERLAP


def pool_key(entry: str, p: dict) -> str:
    return f"{entry}|{p['statement'].strip()}|{p['quote'].strip()}"


def load(path: Path):
    return json.loads(path.read_text(encoding="utf-8"))


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__)
        return 2
    run = load(Path(sys.argv[1]))
    entries = {e["id"]: e for e in load(HERE / "entries.json")}
    gold = {g["entry"]: g for g in load(HERE / "memories.json")["entries"]}

    # The gold file must quote its entries exactly, or the scores mean nothing.
    spans: dict[str, list[tuple[int, int]]] = {}
    for g in gold.values():
        text = entries[g["entry"]]["text"]
        for m in g["memories"]:
            spans[m["id"]] = []
            for ev in m["evidence"]:
                i = text.find(ev)
                if i < 0:
                    sys.exit(f"gold {m['id']}: evidence not in {g['entry']}: {ev!r}")
                spans[m["id"]].append((i, i + len(ev)))

    by_entry = {r["entry"]: r for r in run["entries"]}
    missing = set(gold) - set(by_entry)
    if missing:
        sys.exit(f"run is missing entries: {sorted(missing)}")

    grades_path = Path(sys.argv[1]).with_suffix(".grades.json")
    pool_path = HERE / "runs" / "grades-pool.json"
    pool = load(pool_path)["grades"] if pool_path.exists() else {}
    if grades_path.exists():
        grades = load(grades_path)["grades"]
    elif pool:
        # Grades from the shared pool, by entry, statement and quote.
        grades = {}
        for r in run["entries"]:
            marks = ""
            for p in r["proposals"]:
                if p["kept"]:
                    key = pool_key(r["entry"], p)
                    if key not in pool:
                        sys.exit(f"not graded yet: {key} (run grade_pool.py)")
                    marks += pool[key]
            grades[r["entry"]] = marks
    else:
        grades = None

    t = defaultdict(int)
    groups: dict[str, list[int]] = defaultdict(lambda: [0, 0])  # name → [found, total] core
    details: list[str] = []
    seconds = []

    for eid, g in gold.items():
        r = by_entry[eid]
        e = entries[eid]
        lang = e["lang"]
        seconds.append(r["seconds"])
        found: set[str] = set()
        found_ok: set[str] = set()
        kept_here = [p for p in r["proposals"] if p["kept"]]
        marks = grades.get(eid, "") if grades is not None else None
        if marks is not None and len(marks) != len(kept_here):
            sys.exit(f"grades for {eid}: {len(marks)} letters for {len(kept_here)} proposals with a verbatim quote")
        k = -1
        lines = [f"### {eid} ({g['split']}, {lang}, {len(e['text'])} chars, {r['seconds']:.1f}s)"]
        if r.get("error"):
            t["errors"] += 1
            lines.append(f"- ERROR: {r['error']}")
        for p in r["proposals"]:
            if p.get("other"):
                t["other"] += 1
                lines.append(f"- 👥 about someone else (no statement): «{p['quote']}»")
                continue
            t["raw"] += 1
            if p.get("status"):
                t[f"status_{p['status']}"] += 1
            label = f"`{p['kind']}` {p['statement']} — «{p['quote']}»"
            if not p["kept"]:
                t["dropped"] += 1
                lines.append(f"- ❌ dropped ({p['dropped_because']}): {label}")
                continue
            k += 1
            mark = marks[k] if marks is not None else None
            if mark:
                t[f"before_check_{mark}"] += 1
            if "accepted" in p:
                t["checked"] += 1
                if not p["accepted"]:
                    t["check_rejected"] += 1
                    if mark:
                        t[f"check_rejected_{mark}"] += 1
                    grade = {"o": "🟢 ", "t": "⚪ ", "w": "🔴 "}.get(mark or "", "")
                    lines.append(f"- 🚫 check said no · {grade}: {label}")
                    continue
            t["kept"] += 1
            if p.get("doubted") is not None:
                t["flag_checked"] += 1
                if p["doubted"]:
                    t["doubted"] += 1
                    if mark:
                        t[f"doubted_{mark}"] += 1
            if not g["memories"]:
                t["kept_on_empty"] += 1
            span = (p["start"], p["end"])
            matched = [m for m in g["memories"] if any(overlap(span, s) for s in spans[m["id"]])]
            flags = []
            if matched:
                t["grounded"] += 1
                found.update(m["id"] for m in matched)
                if mark == "o":
                    found_ok.update(m["id"] for m in matched)
                if any(p["kind"] in m["kinds"] for m in matched):
                    t["kind_ok"] += 1
                flags.append("✅ " + ", ".join(m["id"] for m in matched))
            else:
                flags.append("➕ unmatched")
            for trap in g["traps"]:
                if any(word(x).search(p["statement"]) for x in trap["terms"]) and not has_name(
                    p["statement"], trap["names"]
                ):
                    t["misattributed"] += 1
                    flags.append(f"⚠️ misattributed? ({trap['why']})")
                    break
            if lang in ("fr", "en"):
                got = language(p["statement"])
                if got and got != lang:
                    t["wrong_language"] += 1
                    flags.append(f"🌐 {got}")
            if FIRST_PERSON.search(p["statement"]):
                t["first_person"] += 1
                flags.append("👤 first person")
            if p.get("doubted"):
                flags.append("❓ doubted")
            if mark:
                t[f"graded_{mark}"] += 1
                flags.insert(0, {"o": "🟢", "t": "⚪", "w": "🔴"}[mark])
            lines.append(f"- {' · '.join(flags)}: {label}")

        for m in g["memories"]:
            key = "core" if m["core"] else "optional"
            t[f"{key}_total"] += 1
            if m["id"] in found:
                t[f"{key}_found"] += 1
            if m["id"] in found_ok:
                t[f"{key}_found_ok"] += 1
            if m["core"]:
                names = ["all", g["split"], lang] + (["long"] if len(e["text"]) >= LONG else [])
                for name in names:
                    groups[name][1] += 1
                    groups[name][0] += m["id"] in found
                if m["id"] not in found:
                    lines.append(f"- 🕳️ missed {m['id']}: {m['statement']}")
        details.append("\n".join(lines))

    def pct(a: int, b: int) -> str:
        return f"{a}/{b} ({a / b:.0%})" if b else "0/0"

    kept = t["kept"]
    print(f"# Memory extraction: {run['extractor']}\n")
    print(f"{len(gold)} entries, {t['raw']} proposals about the user, {t['errors']} errors, "
          f"{sum(seconds) / len(seconds):.1f}s per entry (max {max(seconds):.1f}s).\n")
    print("| Measure | Result |\n| --- | --- |")
    print(f"| Core memories found (recall) | {pct(t['core_found'], t['core_total'])} |")
    for name in ("dev", "test", "fr", "en", "mixed", "long"):
        if name in groups:
            print(f"| … {name} | {pct(*groups[name])} |")
    if grades is not None:
        print(f"| Core memories found by an accurate statement (hand-graded) | {pct(t['core_found_ok'], t['core_total'])} |")
        print(f"| Kept proposals: accurate (hand-graded) | {pct(t['graded_o'], kept)} |")
        print(f"| Kept proposals: true but trivial | {pct(t['graded_t'], kept)} |")
        print(f"| Kept proposals: wrong | {pct(t['graded_w'], kept)} |")
    print(f"| Optional memories found | {pct(t['optional_found'], t['optional_total'])} |")
    print(f"| Dropped: quote not in the entry | {pct(t['dropped'], t['raw'])} |")
    print(f"| Kept proposals grounded in a gold passage | {pct(t['grounded'], kept)} |")
    print(f"| Kind agrees with gold (grounded only) | {pct(t['kind_ok'], t['grounded'])} |")
    print(f"| Misattributed (trap fired) | {pct(t['misattributed'], kept)} |")
    print(f"| Wrong language | {pct(t['wrong_language'], kept)} |")
    print(f"| First person or \"the user\" | {pct(t['first_person'], kept)} |")
    print(f"| Kept on entries with nothing to remember | {t['kept_on_empty']} |")
    if t["flag_checked"]:
        print("\n## The check (flags, does not drop)\n")
        print("| Measure | Result |\n| --- | --- |")
        print(f"| Doubted | {pct(t['doubted'], t['flag_checked'])} |")
        if grades is not None:
            print(f"| … wrong proposals doubted (caught) | {pct(t['doubted_w'], t['graded_w'])} |")
            print(f"| … trivial proposals doubted | {pct(t['doubted_t'], t['graded_t'])} |")
            print(f"| … accurate proposals doubted | {pct(t['doubted_o'], t['graded_o'])} |")
            print(f"| Wrong among doubted | {pct(t['doubted_w'], t['doubted'])} |")
            undoubted = kept - t["doubted"]
            print(f"| Wrong among not doubted | {pct(t['graded_w'] - t['doubted_w'], undoubted)} |")
    if t["other"] or any(k.startswith("status_") for k in t):
        print("\n## Labels (prompt v6)\n")
        print(f"Marked as about someone else (no statement): {t['other']}. "
              + "Status: " + ", ".join(f"{k[7:]} {v}" for k, v in sorted(t.items()) if k.startswith("status_")) + ".")
    if t["checked"]:
        print("\n## The check\n")
        print("Proposals with a verbatim quote, then the yes/no check on each.\n")
        print("| Measure | Result |\n| --- | --- |")
        print(f"| Rejected by the check | {pct(t['check_rejected'], t['checked'])} |")
        if grades is not None:
            print(f"| … wrong proposals rejected (caught) | {pct(t['check_rejected_w'], t['before_check_w'])} |")
            print(f"| … trivial proposals rejected | {pct(t['check_rejected_t'], t['before_check_t'])} |")
            print(f"| … accurate proposals rejected (lost) | {pct(t['check_rejected_o'], t['before_check_o'])} |")
    print("\n## Details\n")
    if grades is not None:
        print("Hand grades: 🟢 accurate · ⚪ trivial · 🔴 wrong\n")
    print("✅ grounded in gold · ➕ not in gold (read it: extra or wrong) · 🕳️ missed core memory\n")
    print("\n\n".join(details))
    return 0


if __name__ == "__main__":
    sys.exit(main())
