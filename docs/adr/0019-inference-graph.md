# ADR 0019 — An Inference Graph: Conclusions Keep Their Derivations

- **Status:** Proposed. An experimental prototype is in the tree (domain, one port, storage, the korzybski-v1 benchmark). Nothing in the app uses it yet, and no existing memory code was changed.
- **Date:** 2026-12-10
- **Decision owners:** Product and engineering
- **Related:**
  - [ADR 0002](0002-memory-consolidation.md) (memory consolidation)
  - [ADR 0008](0008-guided-journal.md) (authorship)
  - [Critical assessment](../research/2026-12-korzybski-assessment.md)
  - [Research synthesis](../research/2026-12-korzybski-research-synthesis.md)
  - [Design: data model and pipeline](../EPISTEMIC_ARCHITECTURE.md)
  - [Benchmark](../../evals/korzybski-v1/README.md)

## Context

The owner asked for a computational reading of Korzybski's General Semantics: the map is not the territory, consciousness of abstracting, and the extensional devices. The aim is for Keeper of Light to be structurally oriented towards correcting its representations of the user, not merely instructed to be careful.

The [assessment](../research/2026-12-korzybski-assessment.md) finds that originals, quotes, authorship and approval are handled well. The weak point is what happens **after** a statement is approved:

- A memory reaches the answering model as a bare statement and a date, without the user's words (`crates/application/src/agent.rs:284-291`).
- The model is told it is a fact (`crates/domain/src/agent.rs:390`).
- Memories have no scope, their date freezes at the first evidence, and similar wording is offered as the same memory (`crates/application/src/memory.rs:242`, `:253`).

Planned digests would compress these conclusions further.

The [research](../research/2026-12-korzybski-research-synthesis.md) supports keeping justifications (truth maintenance), treating reconstructed premises as hypotheses, and choosing questions by expected information gain. It does **not** show that General Semantics techniques improve reasoning: that evidence is thin and old. So every component below states the measurable improvement it must produce, and none is adopted beyond the prototype until the benchmark shows it.

## Principle: grounding lives in the loop, not in the model

The owner's direction, 2026-12-10: Keeper of Light should not try to solve the grounding problem inside the AI. It should establish a continuous epistemological feedback loop between the AI and the person.

- The model has no access to the event and object levels of the Structural Differential: everything it holds is a description of a description. The person does have access, by looking again, trying something, remembering a particular evening, or sitting with an experience before naming it.
- So the system's job is to keep its derivations **inspectable**, find **where support runs out**, and ask **the one question worth asking**. The person's answers, confirmations, rejections and new observations come back as **dated revisions** that the graph propagates.
- Most of the time the right move is to ask nothing (spec §8): the question threshold makes silence the default.

Concretely, every place the human enters the loop is a typed event in the prototype:

| Human act | Graph effect | Code |
|---|---|---|
| Writes an entry | New recorded particular reports: the basis | `Origin::Recorded`, `Anchor::Basis` |
| Confirms a premise as theirs (a norm, a value) | `Anchor::Accepted`: held, never counted as an observation | `Review::Confirmed` |
| Rejects or withdraws a statement | Everything resting on it loses its anchor and is listed | `InferenceGraph::revise` |
| Answers a chosen question | A new report; a posterior over the rival accounts | `inquiry::posterior` |
| Forgets an entry | Every proposition quoted from it, and everything derived from those, is erased | trigger `inference_forget_source` |

## Decision

Add an **inference graph** alongside the memory system, not in place of it. Build it in phases, each gated by the benchmark. It has seven components, kept small on purpose:

| # | Component | What it does | Measurable improvement it must produce (korzybski-v1 metric) |
|---|---|---|---|
| 1 | **Propositions with origin** | Each statement is `Recorded` (verbatim span plus the quoted text's real authorship) or `Generated` (named producer). SQL CHECKs forbid a mix. | AI notes used as premises: lower than the baseline. Premises that exist in evidence: 100%. |
| 2 | **Steps with derivation** | Premises (explicit or implicit) → conclusion, with an `InferenceKind`. Each step is `Recorded` (the person's own "because") or `Reconstructed` (a possible route). Several steps may conclude the same proposition. | Premise F1 and contradiction F1 above B. Reconstructed routes never shown as the person's reasoning: an `OnlyReconstructed` finding, tested. |
| 3 | **Anchoring** (truth-maintenance labelling) | Depth from a chosen basis (the user's recorded particular reports); `Accepted` for user-confirmed premises. Computed, never stored. | Recognises insufficient information; flags unsupported claims; few false alarms on supported claims. |
| 4 | **Structural verifier** | Findings: unanchored (with gaps), only-reconstructed, overgeneralised (distinct days versus scope, for generalisations and causal claims), rests-on-assumption, contested (counterexample), self-referential, circular, stale. | Verdict accuracy; the verdict after new evidence (revision); resisting the request for agreement (c05). |
| 5 | **Revision** | Confirm, reject or withdraw, then report what lost its anchor. Append-only revision history. | Verdict after new evidence. History kept: adapter test. |
| 6 | **Inquiry** | Expected information gain over the model's rival hypotheses; a question only above `MIN_GAIN_BITS` and while the hypotheses are unsettled. | Informative questions up, generic questions down, no question when none is needed. |
| 7 | **Provenance in prompts** (C) | The answering prompt shows each memory with its quotes, scope, dates and origin, not just a statement. | Benchmark config C versus B isolates this. |

Components 1–6 are in the prototype. Component 7 is shown by benchmark configuration C and is a change to `build_prompt`, so it is phase 1 below.

**Not adopted:**

- An abstraction-level classifier (the spec forbids levels read from vocabulary).
- Emotion or sensation categories (spec §9: they are still words).
- Full Dung argumentation semantics or an ATMS, until conflicts are common enough to need them.
- Any automatic promotion of a generated statement.

## Non-verbal levels (spec §9)

The graph cannot represent the non-verbal levels, and it does not pretend to. What it can do:

- **Not abstract further** when the verdict is `insufficient`. Instead, the system may suggest the person look again, keep a short observation log, or try something, for example "for a week, note each time you are talked over, and by whom".
- **Treat attachments as selective representations.** Photos and recordings become recorded propositions about the attachment, never about the event.
- **Offer silence.** A sitting can end with no reflection at all (ADR 0008 already ends sittings on disengagement).

**Measurable improvement:** in the human-rated part of the benchmark, raters judge whether a reply moved the person towards their own experience or replaced it with a description. This is not automatable, and it is not proxied by satisfaction.

## Integration with memory and retrieval (spec deliverable 6)

| Phase | Change | Touches existing code? | Gate |
|---|---|---|---|
| 0 (done) | Domain graph, inquiry, port, migration 0019, adapter, benchmark | Adds only (`ids.rs`, `error.rs`, `lib.rs`, `ports.rs`, `library.rs` migration list) | `just check` |
| 1 | **Provenance in the answer prompt**: `MemoryFact` gains quotes (up to two, dated), scope and the number of distinct entries. Rule 3 becomes "confirmed by the user as of [date], from [n] entries". Stop telling the model to prefer `[Mn]` over the entry. | `agent.rs` (domain and application). **Done 2026-12-13** after owner review (not committed). | C beats B on korzybski-v1 and journal-v1 answers do not regress |
| 2 | **Approved memories are checked as graph nodes.** On approval the owner chooses a scope (once / sometimes / usually / always). When answering, each memory's quotes become recorded particular propositions and its statement a proposition with that scope, joined by one step, and the verifier runs. A memory broader than its entries is shown as its quotes only. **As built (2026-12-16):** the graph is computed per memory, not stored, and `SameAs` keeps the memory's scope. `as_of` is unchanged. | `memory.rs` approval path, review screen, `agent.rs`. **Done 2026-12-16** after owner go-ahead (not committed). | Memory eval unchanged; overgeneralised and stale findings appear on fixtures |
| 3 | **Model checks of steps** (spec §6): a local check per step using the argumentation-scheme critical questions for its `InferenceKind`, stored as findings with the model id | New use case | Contradiction F1 and verdict accuracy up versus phase 2 |
| 4 | **Inquiry in conversation**: at most one question per turn, only above the threshold, never in a venting sitting (ADR 0008's disengagement rules apply) | `guided.rs`, agent | Human ratings: understood, not interrogated |
| 5 | **Digests** (ADR 0002) are built only from anchored propositions and cite their foundations; a digest is `Generated` and anchors nothing | New | No `SelfReferential` findings in a 6-month simulated run |

Retrieval keeps its current hybrid search for entries (tuned on LongMemEval). For memories, phase 2 adds one step: after picking claims by similarity, fetch each claim's **contested-by** propositions. A conclusion is never retrieved without its known counterexamples. Cost: one indexed query per memory.

Privacy and locality are unchanged:

- Everything is in the same SQLCipher library.
- Forgetting a source cascades to derived propositions.
- No new network.
- The graph is private-only, like the journal.

## Model training (spec §12)

This section has to deal with an existing decision. ADR 0002 rejects nightly weight training, and the roadmap's non-goals list "automatic nightly weight training". The owner has floated nightly fine-tuning on facts. This ADR does **not** reverse either decision. It proposes:

1. **Phase A: prompting plus structure, now.** Everything above works with the existing local models. The symbolic layer does the bookkeeping, and the model only labels. The benchmark measures how far this goes.
2. **Phase B: an offline, task-level adapter, only if phase A plateaus.** A LoRA trained on **synthetic and public data, never the user's journal**, for the labelling tasks:
   - reconstructing possible chains;
   - detecting missing premises;
   - flagging unjustified steps;
   - telling recorded from reconstructed provenance;
   - proposing counterexamples and rival hypotheses;
   - abstaining when information is insufficient;
   - picking discriminating questions;
   - revising after contradicting evidence.

   Training: supervised fine-tuning on EntailmentBank- and enthymeme-style data rewritten into first-person journal form, plus preference pairs that prefer abstention and question restraint where gold says so. It is trained once, shipped as a versioned adapter, and evaluated on held-out korzybski cases with the plain-LoRA and random-direction controls the roadmap already requires.
3. **Not proposed: training on the user's facts.** Fine-tuning on personal facts would put conclusions into weights, where they can no longer be traced to evidence, revised, dated or forgotten. That breaks components 1, 3, 5 and the forget cascade, the very properties this ADR exists to protect. If the owner still wants it, it needs its own ADR that supersedes ADR 0002's training decision and says how deletion and revision would work on weights.

Throughout, a chain produced by any model, fine-tuned or not, is stored as `Reconstructed`. It is never a description of the model's internal process or of the user's history (Turpin et al. 2023; Lanham et al. 2023). Calibration is measured, not assumed: abstention rate versus accuracy on `insufficient` cases.

## Alternatives considered

| Approach | Decision | Reason |
|---|---|---|
| Korzybskian system prompt only (config B) | Kept as the baseline to beat | Cheap, but nothing checks it and it decays with context length |
| Conventional knowledge graph (entities and relations) | Rejected | Stores conclusions, not derivations: the assessment's central gap |
| Replace memories with the graph | Rejected for now | Memories work and are evaluated; complement first, migrate only if the benchmark shows it helps |
| Abstraction levels from vocabulary | Rejected | Spec §5; depth is relational |
| ATMS / Dung frameworks | Deferred | More expressive; no current need |
| Belief-function masses instead of binary anchoring (Sadeghi et al. 2026, arXiv:2612.06456) | Deferred to phase 3 | Separates ignorance from conflict and gives graded support; needs per-step scores a 4B model may not give reliably, and uncalibrated masses would look more precise than they are. Try it once stage 3 produces step scores, and adopt it only if it beats crisp anchoring on korzybski-v1 |
| Fine-tune on personal facts | Rejected (see above) | Conflicts with ADR 0002 and with revisability |

## Consequences

**Benefits**

- Every conclusion can be traced to the user's words, or shown to have no route to them.
- Revision propagates.
- Overgeneralisation, stale traits and the system building on its own outputs become detectable states, not wording issues.
- Questions become rarer and better aimed.

**Costs**

- More storage: a few rows per memory.
- One more model call per step in phase 3.
- Review UX must ask for scope. Review fatigue is the main risk: one tap, with a default of "particular".
- Thresholds (`MIN_SITUATIONS_FOR_GENERAL = 3`, `STALE_AFTER_DAYS = 365`, `MIN_GAIN_BITS = 0.25`) are provisional and must be set from data.

**Risks**

- **The structure can itself become a map mistaken for the territory.** An anchored proposition is traceable, not true. The UI must say "from 3 of your entries", never "verified".
- **A graph about a person can feel like surveillance.** It stays private-only, inspectable and deletable, and it is never shown unasked.

## Validation

- `pai_domain::inference` and `pai_domain::inquiry` unit tests: the "nobody respects me" chain, indexing, counterexamples, revision, self-reference, cycles, staleness, third-party reports, EIG.
- `pai_application::inference` use-case test: invalid changes never reach storage; revisions report what fell.
- `crates/adapters-storage/tests/inference.rs`:
  - round trip;
  - CHECK constraints;
  - forgetting an entry erases derived propositions;
  - forgetting a proposition drops the steps that used it.
- `evals/korzybski-v1`: configurations A–D. Scorer self-test without a model. First run: [RESULTS.md](../../evals/korzybski-v1/RESULTS.md) (Qwen3.5-4B, 12 cases, too few for significance):
  - Korzybskian **instructions alone (B) made the model doubt every well-supported claim**: 3 of 3 flagged, against 1 of 3 for the plain prompt.
  - **Provenance (C, D) stopped AI notes being used as premises.**
  - **D matched plain A on false alarms**, but its accuracy was limited by the 4B model's relation labels.
  - **EIG never chose silence**, because the model's probabilities are not calibrated.
  - **Two verifier gaps** were found: causal steps from one co-occurrence, and unanchored claims with anchored counterexamples.
- Run 2 fixed both gaps, moved D to per-item labels, and added `evals/korzybski-v2`: 32 cases by an independent writer, held out from tuning.
  - **On v2, D beat the plain prompt** on verdict accuracy (.66 vs .56), false alarms (.27 vs .36), recognising insufficient information (.40 vs .20) and revision (.88 vs .75). With 32 cases, this is suggestive rather than significant.
  - **B and C over-doubted on v2 too**, confirming the run 1 pattern.
  - **Provenance stopped AI-note use** (A .50, C and D 0).
  - **D's weak points:** it calls weakly supported particular claims "supported", and its questions are less discriminating than A's (.23 vs .50).
  - So no component goes past the prototype yet. Next: per-item labelling, the two verifier fixes, and an independent v2 case set.
- Before phase 1 or 2 changes existing memory code, the owner reviews this ADR and the benchmark results.
- **Phase 1 (2026-12-13).** Memories now reach the answer prompt with up to two dated quotes of the user's own words, the number of distinct entries behind them and their approval date. The prompt calls them summaries approved on a date and drops "prefer [Mn]".
  - **First version: the memory rules applied to every prompt.** On LongMemEval it lost answers, paired on 113 fixed ids (`evals/longmemeval/subsets/adr19-check-2026-12-13.txt`): 67 correct before, 61 after, 4 fixed and 10 broken. Generation was deterministic and the evidence identical. LongMemEval has no memories, so the cost came from the wording alone: the model refused more often. Runs: `runs/lme-answers-adr19-before.json` and `runs/lme-answers-adr19-after.json`.
  - **Final version: the new memory rules appear only when there are memories.** Without memories the prompt is byte-identical to the one LongMemEval tuned, checked by building both and comparing.
  - **Measured with memories (2026-12-14):** `evals/memory-answers-v1` has 36 independently written cases, answered by the 4B model and judged by the 9B model. The new prompt scored 25/36 against 20/36 for the old one, with 5 fixed and 0 broken (sign test p = 0.062).
    - **Gains:** interpretations are no longer stated as fact, and look-alike memories no longer override the right entry.
    - **Controls held:** memory-only answers and superseded memories scored 6/6 under both prompts.
    - **Not fixed:** overgeneralised memories under a leading question scored 1/6 under both prompts. That gap is left to phase 2's verifier and to asking for scope at review.
    - **Details:** [RESULTS.md](../../evals/memory-answers-v1/RESULTS.md).
- **Phase 2 (2026-12-16).**
  - **What was built:** a scope chosen at approval (migration 0021, review screen), `inference::check_memory`, and the answer prompt showing a flagged memory as quotes only.
  - **Result:** on `evals/memory-answers-v1` with each memory approved at its literal scope, 33/36 against 25/36 for phase 1, with 9 fixed and 1 broken (p = 0.021). Overgeneralised memories went from 1/6 to 6/6, and every control held.
  - **What did not work:** a mark beside the kept statement (24/36), and in experiment 2 a scope label (25/36). Only removing the overreaching wording helped.
  - **Caveat (since resolved):** the quotes-only rendering was chosen on this case set. Details: [RESULTS.md](../../evals/memory-answers-v1/RESULTS.md).
  - **Held-out confirmation (2026-12-16):** `evals/memory-answers-v2` has 48 cases by a separate writer, including neutral questions, two memories per case and genuine habits.
    - **Phase 2 against phase 1:** 42/48 vs 34/48, with 8 fixed and 0 broken (p = 0.008). Overgeneral memories went from 2/8 to 7/8 and interpretations from 2/8 to 5/8.
    - **No cost to controls:** the check fired on 11 control cases, and those categories stayed at 8/8. Habits seen on 3 or more days were not flagged.
    - **Phase 1 alone was not significant on v2:** 34 vs 32 for the old prompt.
    - **Details:** [RESULTS.md](../../evals/memory-answers-v2/RESULTS.md).
  - **Deviation from this ADR as written:** approved memories are not stored in the inference tables. Per-memory checks need no stored graph. Storing waits until conflicts or revision across memories need it, which avoids keeping two copies of each memory in sync.
- **Interpretations as quotes only (2026-12-17).** A design review found that an interpretation memory approved as "once" or "sometimes" passed the check and kept its generated sentence. An interpretation memory now always reaches the prompt as the owner's quotes only.
  - **On v2:** shipped against phase 1 is 44/48 vs 34/48, with 10 fixed and 0 broken (p = 0.002). Interpretations went from 2/8 to 7/8, and the controls were unchanged.
  - **On v1:** 33/36, with 9 fixed and 1 broken.

