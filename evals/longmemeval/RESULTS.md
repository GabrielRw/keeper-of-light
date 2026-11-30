# LongMemEval-S retrieval: results

Run on 2026-11-17 with `crates/bootstrap/examples/longmemeval_retrieval.rs`, scored with `score_retrieval.py`.
Raw rows: `runs/lme-retrieval-s100.json` (100 questions); `runs/lme-retrieval-s6.json` is the 8-question pilot.

## What was measured

- **Data:** LongMemEval_S (cleaned), MIT licence. It is not committed: download it into `data/`, which is gitignored.
- **Setup:**
  - Each question gets its own temporary encrypted library.
  - Each of its about 48 chat sessions is captured as one journal entry ("User: … / Assistant: …"), dated as in the dataset.
  - The entries are chunked and embedded with bge-m3 (Q8_0) exactly as the app does it.
- **Search, three ways:**
  - keyword (FTS5);
  - meaning (sqlite-vec nearest 80 chunks);
  - fused (the app's `SearchPersonalLibrary` with `SearchTuning::default`, top 10).
- **Sample:**
  - 100 questions, stratified by question type.
  - The 30 abstention questions (`_abs`) are excluded, as in the paper's retrieval evaluation.
- **Metrics:**
  - Session level, averaged over questions.
  - `any@k`: at least one answer session is in the top k.
  - `all@k`: every answer session is in the top k.
  - MRR.
  - 66 of the 100 questions have more than one answer session, so `all@k` is the stricter, more telling number.
- **Speed:**
  - About 375 chunks per question, indexed in about 55 s on an M4.
  - Searching itself takes well under a second.
- **No chat model or judge was used.** This measures retrieval only.

## Results

| Mode | any@1 | any@5 | any@10 | all@5 | all@10 | MRR |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| keyword | 0.89 | 0.99 | 0.99 | 0.85 | 0.87 | 0.93 |
| meaning | 0.93 | 0.99 | 0.99 | 0.92 | 0.95 | 0.96 |
| fused (what the app uses) | 0.93 | 0.99 | 0.99 | 0.88 | 0.92 | 0.96 |

Fused search, by question type:

| Type | n | any@5 | all@5 | all@10 | MRR |
| --- | ---: | ---: | ---: | ---: | ---: |
| knowledge-update | 15 | 1.00 | 1.00 | 1.00 | 0.97 |
| multi-session | 26 | 1.00 | 0.77 | 0.85 | 0.98 |
| single-session-assistant | 12 | 1.00 | 1.00 | 1.00 | 1.00 |
| single-session-preference | 6 | 0.83 | 0.83 | 0.83 | 0.72 |
| single-session-user | 14 | 1.00 | 1.00 | 1.00 | 0.93 |
| temporal-reasoning | 27 | 1.00 | 0.81 | 0.89 | 0.98 |

## Reading it

- **Finding one relevant session is solved at this scale.**
  - 99 of 100 questions have an answer session in the top 5.
  - The one miss, `d6233ab6` (preference), is missed by keyword and meaning search alike. A preference question rarely shares words with the session that states the preference.
- **Finding all of them is where the gap is.**
  - The misses are multi-session and temporal questions. Their answer is spread over 2 to 6 sessions.
  - These are the questions the paper finds hardest for the answering model too.
- **Fusion currently costs recall against meaning search alone.**
  - all@10 is 0.92 fused against 0.95 for meaning.
  - On 5 questions (3 multi-session, 2 temporal), meaning search found every answer session but fused search did not. Keyword hits push answer sessions out of the top 10.
  - No question goes the other way.
  - Worth a tuning pass: a lower keyword weight, or a wider fused top k for questions that ask "how many" or "when".

## Compared with the paper

The LongMemEval paper (Wu et al., ICLR 2025) reports its retrieval table on the **M** set (about 500 sessions per question), not on S (about 48). With Stella V5 and session-level keys it reports recall@5 0.706 and recall@10 0.783. With keys expanded with extracted facts, it reports 0.732 and 0.862. Those numbers are not directly comparable with ours:

- S is about ten times smaller, so recall is much easier.
- The paper's headline recall is `recall_all`, with NDCG as well.

Our all@10 of 0.92 on S says retrieval is not the bottleneck at the size of a personal journal of a few months. It does not tell how we would do at M scale (years of entries).

## Limits

- 100 of 470 non-abstention questions. With n = 6 for preference questions, per-type numbers are rough.
- Sessions are long chat transcripts, not journal entries. Retrieval on the user's own writing is measured by `evals/journal-v1`, not here.
- `total_seconds` in the run file covers only the last resumed stretch. The run was paused twice by the memory watchdog and resumed.

## Next

- Run on the M set, or a sample of it, to see how recall holds at about 500 sessions.
- Tune fusion against meaning-only on the multi-session questions above.
- Answering run: give the 4B model the top sessions and judge its answers, on about 100 questions.
