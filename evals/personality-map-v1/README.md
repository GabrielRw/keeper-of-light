# personality-map-v1

Can the app's local model read, one entry at a time, the observable things a personality map would count, without inventing them? Design from the audit, [docs/research/2026-12-personality-map-audit.md](../../docs/research/2026-12-personality-map-audit.md) §4.

**Everything here is fictional.** No real diary is used, and none should be: no consented, labelled diary corpus exists, and scraping living people's diaries is ruled out.

## How it works

1. **`simulate.py`: dice decide the truth.**
   - Each persona is an IPIP-50 answer sheet drawn from latent trait scores.
   - Events come from a calendar that does not depend on traits (meetings, deadlines, invitations, disagreements, setbacks, chances to try something new).
   - What the persona does about each event is drawn with a trait-dependent probability of moderate size.
   - Whether they write that day follows a separate selection model: neutral, writes when upset, or weekdays only.
   - Adversarial kinds:
     - a tired extravert (high extraversion, writes mostly when upset);
     - a calm person with one bad month;
     - a weekday-only writer;
     - a person with about 15 entries.
2. **`persona_write` (Rust example): the writer only writes prose.**
   - A local model turns each day's events into an entry. It is given a voice sheet and no trait words.
   - Two writer families, alternating by persona: Qwen3.5-4B and Gemma-4-E4B. This lowers the chance that the writer and the reader share stereotypes.
3. **`persona_label` (Rust example): the app's reader.**
   - Qwen3.5-4B answers the 20 frozen items in `items.json` for ONE entry, under a grammar: `no`, or `yes` with a verbatim quote.
   - Quotes are checked with the app's `locate_quote`.
4. **`score_items.py`:** item precision, recall and false-yes rate against the simulated truth, overall and per writer.

## Stop rules (set before any run)

- Quotes found in their entry: at least 95%.
- Item precision: at least 0.85, and false yes at most 5%; an item failing either is dropped.
- A trait needs both items on each pole to be drawn.
- Trait-level rules (recovery, range coverage, split-half, false tags) come with the full test set: 40 test personas plus these 10 development personas.

## Run

```text
cd evals/personality-map-v1 && python3 -I simulate.py dev > runs/plans-dev.json && cd ../..
cargo build --release -p pai-bootstrap --example persona_write --example persona_label
./target/release/examples/persona_write models evals/personality-map-v1/runs/plans-dev.json evals/personality-map-v1/runs/entries-dev.json 20 alternate
./target/release/examples/persona_label models evals/personality-map-v1/items.json evals/personality-map-v1/runs/entries-dev.json evals/personality-map-v1/runs/labels-dev.json
cd evals/personality-map-v1 && python3 -I score_items.py runs/labels-dev.json
```

Run 2 (items-v2, writer prompt v2) is the same with `simulate.py dev2`, 25 entries per persona, and `items-v2.json`:

```text
./target/release/examples/persona_write models evals/personality-map-v1/runs/plans-dev2.json evals/personality-map-v1/runs/entries-dev2.json 25 alternate
./target/release/examples/persona_label models evals/personality-map-v1/items-v2.json evals/personality-map-v1/runs/entries-dev2.json evals/personality-map-v1/runs/labels-dev2.json
cd evals/personality-map-v1 && python3 -I score_items.py runs/labels-dev2.json
```

Run 1 entries were written with the first writer prompt (it allowed small added details and a word on how the day felt). It is in git history.

Run 3 asks about one trait per call, on run 2's entries. The run resumes if it is stopped. Disagreements then go to blind judges, who see only `cases-<n>.json` and write `verdicts-<n>.json`:

```text
./target/release/examples/persona_label models evals/personality-map-v1/items-v2.json evals/personality-map-v1/runs/entries-dev2.json evals/personality-map-v1/runs/labels-dev2-per-trait.json per-trait
cd evals/personality-map-v1
python3 -I make_cases.py runs/labels-dev2-per-trait.json runs/adjudicate-per-trait 4 runs/adjudicate
python3 -I score_adjudicated.py runs/labels-dev2-per-trait.json runs/adjudicate runs/adjudicate-per-trait
```

Results: [RESULTS.md](RESULTS.md).
