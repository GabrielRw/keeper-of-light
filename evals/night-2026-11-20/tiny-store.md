# Tiny-library search eval (journal-v1 questions)

Each question's relevant entries plus random other entries, 3 seeds per size. Model: bge-m3-q8_0.

| Method | hit@1, 3 entries | MRR, 3 | hit@1, 10 entries | MRR, 10 | hit@1, 30 entries | MRR, 30 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| keyword (BM25) only | 0.72 | 0.755 | 0.61 | 0.689 | 0.45 | 0.577 |
| meaning only | 0.95 | 0.975 | 0.89 | 0.926 | 0.74 | 0.835 |
| RRF kw×0.3 sim≥0.5 (before 2026-11-19) | 0.96 | 0.957 | 0.89 | 0.917 | 0.76 | 0.844 |
| RRF kw×0.1 sim≥0.3 (current default) | 0.95 | 0.975 | 0.81 | 0.891 | 0.73 | 0.833 |
| RRF kw×0.1 sim≥0.3 k=20 | 0.95 | 0.975 | 0.84 | 0.907 | 0.73 | 0.831 |
| RRF kw×0.1 sim≥0.3 k=10 | 0.96 | 0.979 | 0.87 | 0.918 | 0.73 | 0.827 |
| RRF kw×0.1 sim≥0.3 k=5 | 0.95 | 0.975 | 0.89 | 0.927 | 0.74 | 0.834 |
| RRF kw×0.3 sim≥0.3 k=10 | 0.95 | 0.975 | 0.81 | 0.894 | 0.73 | 0.832 |
| RRF kw×0.3 sim≥0.5 k=10 | 0.96 | 0.957 | 0.89 | 0.917 | 0.76 | 0.844 |
| RRF kw×0.1 sim≥0.0 k=10 | 0.96 | 0.979 | 0.87 | 0.918 | 0.73 | 0.827 |
| min-max 50/50 sim≥0.3 | 0.90 | 0.950 | 0.73 | 0.847 | 0.54 | 0.716 |
| capped BM25 50/50 sim≥0.3 | 0.91 | 0.954 | 0.73 | 0.838 | 0.53 | 0.690 |
| capped BM25 kw×0.5 sim≥0.3 | 0.93 | 0.965 | 0.75 | 0.853 | 0.57 | 0.722 |

Searches per size: 3 entries: 141, 10 entries: 150, 30 entries: 150.
