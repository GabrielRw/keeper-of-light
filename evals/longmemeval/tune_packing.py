"""Tune evidence packing offline on a passage dump (longmemeval_passages.rs).

    python3 evals/longmemeval/tune_packing.py evals/longmemeval/runs/lme-passages-200.json

The metric is answer-turn recall: the share of answer turns (the oracle's
`has_answer`) whose text the packed evidence covers, and the share of
questions with every answer turn covered. A turn counts as covered when the
chosen chunks hold at least half of it, or 400 bytes of it for long turns.
No chat model is needed, so a strategy is scored in seconds.

Strategies:
- `session`: the answer eval's packing before 2026-11-24. Top sessions (the
  dated ones first), passages by cosine within each, round-robin, stopping
  at the first passage that does not fit.
- `hybrid`: every chunk of the candidate sessions ranked together by
  reciprocal-rank fusion of cosine and BM25 (global ranks), plus a prior for
  the session's search rank; chunks are taken best first while they fit.
"""

import json
import sys
from itertools import product

BUDGET = 20_000


def covered(turn, picked):
    s, e = turn
    need = min((e - s) / 2, 400)
    got = sum(max(0, min(e, ce) - max(s, cs)) for cs, ce in picked)
    return got >= need


def score(questions, pack):
    turns = hit = full = n = 0
    for q in questions:
        chosen = pack(q)  # {session index: [(start, end)]}
        all_in = True
        any_turn = False
        for s in q["sessions"]:
            for t in s["answer_ranges"]:
                any_turn = True
                turns += 1
                if covered(t, chosen.get(s["session"], [])):
                    hit += 1
                else:
                    all_in = False
        # Answer turns in sessions never retrieved count as missed.
        missing = q["gold_sessions"] - sum(1 for s in q["sessions"] if s["gold"])
        if missing > 0:
            all_in = False
        if any_turn or missing:
            n += 1
            full += all_in
    return hit / max(turns, 1), full / max(n, 1)


def session_order(q, top):
    """Search top `top` (by rank), dated sessions first, as the answer eval does."""
    ranked = [s for s in q["sessions"] if s["search_rank"] is not None and s["search_rank"] < top]
    ranked.sort(key=lambda s: s["search_rank"])
    dated = [s for s in q["sessions"] if s["dated"]]
    return dated + [s for s in ranked if not s["dated"]]


def pack_session(top=5, budget=BUDGET):
    def pack(q):
        sessions = session_order(q, top)
        lists = [sorted(s["chunks"], key=lambda c: -c["cosine"]) for s in sessions]
        picked, used = {}, 0
        for r in range(max((len(x) for x in lists), default=0)):
            for s, lst in zip(sessions, lists):
                if r < len(lst):
                    c = lst[r]
                    ln = len(c["text"].encode())
                    if used + ln > budget:
                        return picked
                    used += ln
                    picked.setdefault(s["session"], []).append((c["start"], c["end"]))
        return picked

    return pack


def pack_hybrid(top=10, budget=BUDGET, k=60, w_kw=1.0, w_sess=1.0, per_session_first=False, gap=7):
    def pack(q):
        sessions = session_order(q, top)
        cands = []
        for si, s in enumerate(sessions):
            for c in s["chunks"]:
                cands.append((s, si, c))
        if not cands:
            return {}
        by_cos = sorted(range(len(cands)), key=lambda i: -cands[i][2]["cosine"])
        kw = [i for i in range(len(cands)) if cands[i][2]["bm25"] is not None]
        by_kw = sorted(kw, key=lambda i: -cands[i][2]["bm25"])
        sc = [0.0] * len(cands)
        for r, i in enumerate(by_cos):
            sc[i] += 1 / (k + r + 1)
        for r, i in enumerate(by_kw):
            sc[i] += w_kw / (k + r + 1)
        for i, (s, si, c) in enumerate(cands):
            sc[i] += w_sess / (k + si + 1)
        order = sorted(range(len(cands)), key=lambda i: -sc[i])
        picked, used, seen = {}, 0, set()
        if per_session_first:
            # Every session's best chunk first.
            for i in order:
                s = cands[i][0]["session"]
                if s in seen:
                    continue
                seen.add(s)
                c = cands[i][2]
                ln = len(c["text"].encode())
                if used + ln <= budget:
                    used += ln
                    picked.setdefault(s, []).append((c["start"], c["end"]))
        for i in order:
            s, c = cands[i][0]["session"], cands[i][2]
            if (c["start"], c["end"]) in picked.get(s, []):
                continue
            ln = len(c["text"].encode()) + gap
            if used + ln <= budget:
                used += ln
                picked.setdefault(s, []).append((c["start"], c["end"]))
        return picked

    return pack


def main():
    qs = json.load(open(sys.argv[1]))["questions"]
    qs = [q for q in qs if not q["abstention"]]
    print(f"{len(qs)} questions\n")
    print("| Strategy | Turn recall | All turns |\n| --- | ---: | ---: |")
    for top in (5, 10):
        r, f = score(qs, pack_session(top))
        print(f"| session top {top} | {r:.3f} | {f:.3f} |")
    rows = []
    for top, k, w_kw, w_sess, first in product((5, 7, 10), (10, 30, 60), (0.0, 0.5, 1.0), (0.0, 1.0, 3.0), (False, True)):
        r, f = score(qs, pack_hybrid(top, BUDGET, k, w_kw, w_sess, per_session_first=first))
        rows.append((f, r, top, k, w_kw, w_sess, first))
    rows.sort(reverse=True)
    for f, r, top, k, w_kw, w_sess, first in rows[:15]:
        print(f"| hybrid top {top} k {k} kw {w_kw} sess {w_sess} first {first} | {r:.3f} | {f:.3f} |")


if __name__ == "__main__":
    main()
