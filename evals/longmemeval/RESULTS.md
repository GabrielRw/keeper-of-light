# LongMemEval-S retrieval: results

The run was done on 2026-11-18 with `crates/bootstrap/examples/longmemeval_retrieval.rs` and scored with `score_retrieval.py`. The raw rows are in `runs/`:

- `runs/lme-retrieval-full.json`: all 470 questions.
- `runs/lme-retrieval-s100.json`: the earlier stratified sample of 100 questions, which the full run started from.
- `runs/lme-retrieval-s6.json`: the pilot.

## What was measured

- **Data:**
  - LongMemEval_S (cleaned), under the MIT licence.
  - It is not committed. Download it into `data/`, which git ignores.
- **Setup:**
  - Each question gets its own temporary encrypted library.
  - Each of its 48 or so chat sessions is captured as one journal entry ("User: … / Assistant: …"), dated as in the dataset.
  - The entries are chunked and embedded with bge-m3 (Q8_0), the same way the app does it.
- **Search, three ways:**
  - Keyword: FTS5.
  - Meaning: sqlite-vec, nearest 80 chunks.
  - Fused: the app's `SearchPersonalLibrary` with `SearchTuning::default`, top 10.
- **Questions:**
  - All 470 non-abstention questions.
  - The 30 abstention questions (`_abs`) are left out, as in the paper's retrieval evaluation.
- **Metrics:**
  - At session level, averaged over questions.
  - `any@k`: at least one answer session is in the top k.
  - `all@k`: every answer session is in the top k.
  - MRR.
  - 300 of the 470 questions have more than one answer session, so `all@k` is the stricter and more telling number.
- **Speed:**
  - About 375 chunks per question, indexed in about 58 s on an M4.
  - The search itself takes well under a second.
- **Scope:** no chat model or judge is involved. This measures retrieval only.

## Results (470 questions)

| Mode | any@1 | any@5 | any@10 | all@5 | all@10 | MRR |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| keyword | 0.82 | 0.96 | 0.98 | 0.82 | 0.87 | 0.88 |
| meaning | 0.90 | 0.99 | 1.00 | 0.90 | 0.96 | 0.94 |
| fused (what the app uses) | 0.91 | 0.99 | 0.99 | 0.88 | 0.92 | 0.94 |

Fused search, by question type:

| Type | n | any@5 | all@5 | all@10 | MRR |
| --- | ---: | ---: | ---: | ---: | ---: |
| knowledge-update | 72 | 1.00 | 0.97 | 0.99 | 0.99 |
| multi-session | 121 | 0.98 | 0.79 | 0.87 | 0.94 |
| single-session-assistant | 56 | 1.00 | 1.00 | 1.00 | 1.00 |
| single-session-preference | 30 | 0.97 | 0.97 | 0.97 | 0.78 |
| single-session-user | 64 | 1.00 | 1.00 | 1.00 | 0.94 |
| temporal-reasoning | 127 | 0.98 | 0.79 | 0.85 | 0.92 |

The 100-question sample had come out close to these numbers: fused all@10 was 0.92, and meaning-only was 0.95.

## Reading it

- **Finding one relevant session is solved at this scale.**
  - 99% of questions have an answer session in the top 5.
  - Fused search misses all answer sessions in the top 10 for only 5 questions.
  - Two of those 5 are missed by every mode: `d6233ab6` (preference) and `eac54add` (temporal).
- **Finding all of them is where the gap is.**
  - Multi-session and temporal questions reach only 0.85–0.87 all@10. Their answers are spread over 2 to 6 sessions.
  - These are also the questions the paper finds hardest for the answering model.
- **Fusion costs recall compared with meaning search alone.**
  - all@10 is 0.92 for fused search and 0.96 for meaning search.
  - On 24 questions, meaning search found every answer session and fused search did not. Fused search beats meaning search on only 4.
  - Keyword search alone loses on 46 and wins on 3.
  - Keyword hits push answer sessions out of the top 10.
  - This is the clearest improvement available. Options:
    - lower the weight given to keyword hits;
    - let keyword hits only add to meaning hits, never displace them;
    - return a wider top k for "how many" and "when" questions.

## Compared with the paper

The LongMemEval paper (Wu et al., ICLR 2025) reports its retrieval table on the **M** set (about 500 sessions per question), not on S (about 48). With Stella V5 and session-level keys, it reports recall@5 of 0.706 and recall@10 of 0.783. With keys expanded by extracted facts, it reports 0.732 and 0.862.

Those numbers are not directly comparable with ours:

- S is about ten times smaller, so recall is much easier.
- The paper's headline recall is `recall_all`, and it adds NDCG.

Our all@10 of 0.92 on S says that retrieval is not the bottleneck at the size of a few months of personal journal. It says nothing about how the app would do at M scale (years of entries).

## Limits

- Sessions are long chat transcripts, not journal entries. Retrieval on the user's own writing is measured by `evals/journal-v1`, not here.
- The memory watchdog paused the run several times, when other jobs on the machine used the RAM, and it was resumed each time. So `total_seconds` in the run file covers only the last stretch.

## Next

- Tune fusion so it never does worse than meaning-only search, checked against the 24 questions above.
- Run on the M set, or a sample of it, to see how recall holds up at about 500 sessions.
- Answering run: give the 4B model the top sessions and judge its answers, on about 100 questions.
