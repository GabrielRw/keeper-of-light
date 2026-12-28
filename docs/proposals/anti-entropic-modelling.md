# Proposal — Anti-Entropic Personal Modelling

- **Status:** Proposal for owner review. Nothing here is built. No code, ADR, migration or eval was changed to write it.
- **Date:** 2026-12-16
- **Answers:** the owner's specification "Keeper of Light — Anti-Entropic Personal Modelling", section 12, deliverables 1–7.
- **Depends on:** [ADR 0002](../adr/0002-memory-consolidation.md), [ADR 0008](../adr/0008-guided-journal.md), [ADR 0019](../adr/0019-inference-graph.md) phases 1–2 (uncommitted on `epistemic-memory` at the time of writing). Implementation waits until that work lands.

## Summary

- The repository has no "personal profile" or "AI double". What exists is a reviewed memory store, a per-memory check against its own quotes, and an inference graph that is fully written but not used by the app. The graph already has almost every structure the spec asks for.
- So this proposal adds **no profile store and no new memory kind**. A motivational hypothesis is a *generated proposition in the existing inference graph*, with premises that are the owner's quoted words, counter-evidence as graph conflicts, and rivals as competing propositions.
- **A hypothesis never reaches the answer prompt as a statement.** The evals show a 4B model repeats any broad wording it is given. A confirmed hypothesis acts only as a *retrieval key*: it decides which of the owner's quotes are shown together, including the ones that cut against it.
- Of the spec's 12 dimensions, 4 are observable in journal text, 4 are usable only when the owner says them in their own words, and 4 should not be built (unexpressed potential, symbiosis, coherence, and defensive orientation as an AI inference).
- Three parts of the spec conflict with written decisions. They are listed in section 8.
- Step 0 needs no app code: two blind-written case sets run on the existing harnesses (one needs a new arm in its runner). If the hypothesis arms do not beat today's pipeline there, the rest should not be built.

The spec's philosophy (meaning as anti-entropic, with a dopaminergic dimension) is treated here as the owner's hypothesis. Nothing below depends on it being true, and the word "anti-entropic" appears in no prompt or stored statement (section 4.5).

---

## 1. What exists today, and its limits

### 1.1 Implemented (committed, or uncommitted phase 2 where marked)

| Capability | Where | Notes |
|---|---|---|
| Typed memories; `Interpretation` is the only hypothesis kind | `crates/domain/src/memory.rs:27-40`, `:81-83` | 11 kinds, including `Experience`, `Value`, `Opinion`, `Decision`. |
| Verbatim evidence with source, byte span and date | `memory.rs:99-111`; quotes not found in the entry are dropped (`validate`, `memory.rs:291`) | |
| Candidate → owner review → claim; nothing auto-promoted | `memory.rs:193-229`; `crates/application/src/memory.rs:214-285` (`ApproveCandidate`) | ADR 0002 line 70. |
| Same as / updates, history kept | `Relation`, `memory.rs:233-240`; `superseded_by` | Only `Opinion`, `Preference`, `Value`, `Decision` can change (`memory.rs:74-79`). |
| Extractor reads **one entry at a time**; fields who → status → statement → kind; a second yes/no check sets `doubted` | `crates/adapters-model/src/extractor.rs:63-94` (prompt), `:51-61` (check), `:33-46` (grammar), `:28` (`memories-v6`) | At most one interpretation per entry (`:81-83`). |
| `status` (did / wants_or_plans / feels_or_thinks / habit) kept on the candidate | `Occurrence`, `memory.rs:115-121`; migration `0005_candidate_doubt.sql` | Not copied to the claim: `memory_fact` sets `occurrence: None, doubted: false` (`crates/application/src/agent.rs:601-602`). Reachable through `memory_candidates.claim_id`. |
| Scope chosen at approval (once / sometimes / usually / always) — *uncommitted* | `Scope`, `crates/domain/src/inference.rs:65-74`; migration `0021_memory_scope.sql`; `apps/desktop/src/features/memory/review-queue.tsx:48-53`, `:134-160` | |
| A memory checked against its own quotes — *uncommitted* | `check_memory`, `inference.rs:883`; `MemoryCheck`, `:866-873`; thresholds `:54-59` (3 days for "usually/always", stale after 365 days) | Computed per memory, not stored (ADR 0019 line 187). |
| Flagged memory shown as quotes only — *uncommitted* | `build_prompt`, `crates/domain/src/agent.rs:524-532` | |
| Memories reach answers by similarity, at most 5, two quotes each | `relevant_memories`, `application/src/memory.rs:370-393`; `MAX_MEMORIES`, `application/src/agent.rs:55-57`; `MAX_MEMORY_QUOTES`, `domain/src/agent.rs:208-210` | Superseded and `needs_review` memories are excluded. |
| `needs_review` after a source is edited or deleted; `ConfirmMemory` | migration `0020_memory_review.sql`; `application/src/memory.rs:321-337`; `memory-list.tsx:95` | |
| Authorship per text; AI questions are never extracted | ADR 0008 lines 12-25; `Authorship`, `crates/domain/src/privacy.rs:93-98` | |
| **Inference graph**: propositions with origin, steps with derivation, anchoring, verifier, conflicts, revision history, forget cascade | `inference.rs:109-117` (`Origin`), `:176-190` (`Proposition`), `:225-240` (`InferenceKind`), `:281-288` (`Derivation`), `:320-332` (`Anchor`), `:351-397` (`Finding`), `:498` (`add_conflict`), `:512` (`revise`), `:734` (`verify`); tables and trigger in migration `0019_inference_graph.sql`; use cases in `crates/application/src/inference.rs:40-90` | **Not wired into the app.** Only `check_memory` uses the domain types at run time. |
| Question choice by expected information gain | `crates/domain/src/inquiry.rs` (`MIN_GAIN_BITS`, `:20`) | Prototype. On korzybski-v1 it never chose silence because the model's probabilities are not calibrated (ADR 0019 line 165). |

### 1.2 Not implemented

- Any longitudinal model of the person. There is no profile, digest or "AI double" in the code. `grep` finds "profile" only for writing style. Digests are planned (ADR 0019 phase 5) and unbuilt.
- Anything that reads **across** entries. The extractor sees one entry, and a candidate carries exactly one evidence span (`memory.rs:197`).
- Counter-evidence on a memory. ADR 0019 phase 2 planned "fetch each claim's contested-by propositions" (line 90). Phase 2 as built skipped it.
- Rival explanations, stored anywhere.
- A record of who wrote a memory's wording. A claim's statement is the extractor's, possibly edited by the owner. Only `check_memory` names it, as a constant (`inference.rs:876`).

### 1.3 Limits that matter for this spec

1. **Labels do not restrain the answer model.** `shows="one occasion"`, a mark beside the statement and a scope label all failed (24–25 of 36). Removing the wording worked (33 of 36, p = 0.021, `evals/memory-answers-v1/RESULTS.md`). That result was chosen on its own case set, and the held-out `memory-answers-v2` has a run log but no scored result yet.
2. **Korzybskian instructions alone made the model doubt everything** (korzybski-v1 config B flagged 3 of 3 well-supported claims). A prompt that says "be careful about meaning" will do the same.
3. **The extractor gives other people's wishes and reactions to the writer** in about half of the proposals it doubts, and it doubts only 10% (`evals/memory-e2e-v1/RESULTS.md`). A motivational reading built on unreviewed proposals would inherit that.
4. **The 4B model's relation labels are the weak point** of the graph configuration (korzybski-v1 run 1, point 3). Any design that asks it for subtle labels (embodied versus self-persuaded, fear versus desire) rests on its weakest skill.
5. **An interpretation approved as "once" or "sometimes" is not checked**, so its generated statement reaches the prompt (`check_memory` only flags general scopes). This gap exists today, without this proposal.

---

## 2. Where anti-entropic modelling fits

### 2.1 The spec's five levels are graph positions, not labels

ADR 0019 refuses an abstraction-level classifier (line 64): depth is relational. The spec's levels map onto structures that already exist, with no classifier:

| Spec level (§4) | Existing structure | Anchor |
|---|---|---|
| Reported event: "spent three hours on the project" | `Origin::Recorded`, author `User`, `Scope::Particular`; memory kind `Event`/`Fact`, status `did` | `Basis` |
| Reported experience: "felt energised, lost track of time" | Same, memory kind `Experience`, status `feels_or_thinks` | `Basis`. It is a report of a feeling, still words (ADR 0019 line 65). |
| The person's interpretation: "this was meaningful", "my purpose is X" | `Origin::Recorded`, author `User`, scope `Some`/`Most`/`All`; kind `Opinion`/`Value` | Not a foundation: a person's own general statement is recorded as said, and its support comes only through derivations (`inference.rs` module doc). `Accepted` once confirmed. |
| AI inference: "this may express a generative motivation" | `Origin::Generated { by }`, one step of kind `Interpretation`, `Causal` or `Generalisation`, `Derivation::Reconstructed` | `Derived { depth: 1 }` |
| Higher-order abstraction: "advancing consciousness is central" | `Generated`, premises include other derived propositions | `Derived { depth ≥ 2 }`; `SelfReferential` if it rests only on generated text |

The single distinction that needs a model label is event versus experience, and that label already exists: the extractor's `status`.

### 2.2 What a hypothesis keeps (spec §4 list)

| Spec asks for | Held as |
|---|---|
| Original experiential evidence | Premises: `Recorded` propositions built from the evidence spans of **approved** memories |
| Source and temporal context | `EvidenceSpan` (source, segment, bytes, `written_at`); proposition `as_of` |
| Inference depth and dependencies | `anchoring()` depth; `foundations()` |
| Person or AI as author | `Origin` (SQL CHECK forbids a generated text stored as the user's); `Derivation::Recorded` versus `Reconstructed` |
| Supporting and contradictory evidence | Premises; `add_conflict` with a recorded proposition → `Finding::Contested` |
| Alternative explanations | A rival `Generated` proposition, in conflict with the hypothesis, with its own step |
| Missing information | `Proposition::limits` (up to 8 one-line notes); `gaps()` |
| Subsequent revisions | `inference_revisions` (append-only); `revise` reports what lost its anchor |

Nothing in this table is new.

### 2.3 The 12 dimensions against what journal text can show

"Observable" means: a person can point at a sentence the owner wrote. "4B" means the local model can be asked for it with a yes/no or pick-one answer.

| Dimension | Observable in text? | Decision |
|---|---|---|
| **Experiential vitality** | Yes: an experience report beside an activity in the same entry | **Build first.** Rule-based pairing, no model (4.2). |
| **Motivational potential** | Partly: a plan (`wants_or_plans`) later followed by a `did` | **Build as a count**, shown to the owner only. No statement. |
| **Generative feedback** | Partly: the owner reports seeing an effect and then wanting more, on 2+ days | **Hypothesis**, as a conditional (4.3). Needs `MIN_SITUATIONS_FOR_CAUSAL`. |
| **Anti-entropic direction** (cross-domain pattern) | Only as a pattern over many entries | **Hypothesis, last step, most at risk.** Gated on two evals. |
| **Systems of identification** | Yes, when stated: "I'd do anything for the choir" | **Owner's words only.** No entity or relation table: ADR 0019 rejected a conventional knowledge graph (line 124). The system's name lives in the quotes. |
| **Continuity** | Only as a declared wish | **Owner's words only** (`Value`, `wants_or_plans`). Never inferred. |
| **Embodied motivation** | Only when the owner contrasts it: "had to force myself" / "didn't notice the time" | **Owner's words only.** The absence of such a sentence shows nothing. |
| **Fragmentation** | A declared value and a contrary experience report can both be quoted | **Build as a conflict pair**, shown side by side, never named "fragmentation" and never resolved. |
| **Defensive orientation** | Only when the owner says so: "I keep it going because I'm scared of…" | **Do not infer.** Attributing fear is the `Attribution` step the extractor gets wrong, and it is close to the product non-goal "psychological diagnosis". May appear as a *rival* for the owner to consider, never as the conclusion. |
| **Unexpressed potential** | No. It is an inference from what is absent | **Drop.** At most a question in a guided sitting (ADR 0019 phase 4), never a stored statement. |
| **Symbiosis** | No. It claims something about the state of the other system | **Drop** as a modelled dimension. The owner can write it. |
| **Coherence** | No. It is a global judgement | **Drop.** It is a score by another name, and the spec forbids scores. |

---

## 3. Minimum architectural and schema changes

**Steps 0 and 1 need no schema change.** Step 0 is eval-only. Step 1 is a computed view over approved memories.

**Step 2 uses the tables of migration 0019 as they are**, plus one column:

```sql
-- 0022 (proposed): which approved memory a recorded premise was taken from.
ALTER TABLE inference_propositions ADD COLUMN claim_id TEXT;
CREATE INDEX inference_propositions_by_claim ON inference_propositions (claim_id);
```

Why: the existing trigger erases propositions when a **source** is forgotten. The owner can also forget a **memory** while keeping its entry (`ForgetMemory`, `application/src/memory.rs:306-318`). A hypothesis must lose that premise too, or the owner's "forget" would leave a trace. With `claim_id`, `forget_claim` deletes the premise, and the existing `inference_premise_gone` trigger handles the step.

Not proposed:

- A profile table, a dimension table, scores, or an entity/relation store.
- A new `MemoryKind`. `memory_claims.kind` has no CHECK, so one could be added without a migration, but a hypothesis as a claim would be one statement with a list of quotes. It would have no place for counter-evidence, rivals or depth, and it would sit in the pool that `relevant_memories` feeds to the prompt. The graph has all of those and feeds nothing.
- Copying memories into the graph. ADR 0019 line 187 avoided two copies of each memory. Here only the *quotes* used as premises are copied; spans are immutable and cascade with their source.

Code that would be added (application layer): one use case to compute pairs (step 1), one to propose hypotheses (step 2), a `PatternProposer` port beside `MemoryExtractor`, and the wiring of `InferenceRepository` in bootstrap. The review queue gains a second card type.

This would be the **first use of the stored graph by the app**, and ADR 0019 is still "Proposed". The owner should accept or amend that ADR first.

---

## 4. Mechanisms

### 4.1 Rules that apply everywhere

1. **Inputs are approved memories only**, never pending or doubted candidates. The owner's review is the only defence measured so far against misattribution (limit 3).
2. **The symbolic layer does the bookkeeping; the model only labels** (ADR 0019 line 103). Counting days, spans and conflicts is Rust. The model answers constrained questions.
3. **A hypothesis is `Generated`, `Unreviewed`, scope `Some`.** It is never `Most` or `All`: "may", not "is".
4. **No hypothesis text in an answer prompt** (4.6).
5. **Silence is the default.** No pattern is proposed below the thresholds, and at most one hypothesis card waits in the queue at a time (review fatigue, ADR 0019 line 144).

### 4.2 Extraction: activity–experience pairs (no model)

Group approved memories by `source_id`. Within one entry, pair each memory whose candidate had status `did` or `habit` (the activity) with each whose status was `feels_or_thinks` and kind `Experience` (the report). A pair is two quotes from the same entry and day. No valence is assigned: ADR 0019 does not adopt emotion categories, and the quote says what it says.

Then cluster pairs whose activity quotes are similar, with the existing claim vectors and `SIMILAR_TO_MEMORY` (0.85). A cluster is "the same activity on different days".

Output, for the owner only: "Teaching — 4 entries between 3 March and 20 May", with the quotes. This is the spec's *experiential vitality*, as a list of the owner's sentences. Declared convictions (kind `Value`/`Opinion` with no paired activity) are listed separately as "things you have said matter". That separation is the spec's §5 distinction, made by structure and not by a model.

### 4.3 Inference: proposing one hypothesis

Run during consolidation, after extraction, when a cluster has pairs on **3 or more distinct days spread over 30 or more days**. The first threshold is `MIN_SITUATIONS_FOR_GENERAL`. The second is new and provisional; it is what separates a two-week enthusiasm from something that lasted.

The model sees only quotes with dates (at most 8, each 200 characters, as in `MAX_MEMORY_QUOTE_CHARS`), numbered. Calls, each grammar-constrained:

1. **Propose or abstain.** "Is there one thing these have in common about when the writer feels this way? Answer `none`, or one sentence starting with 'May…', and the numbers it rests on." A conditional form is asked for ("…when X") because spec §8 wants conditions, and a condition is more falsifiable than a trait.
2. **Check each premise**, yes/no, as the extractor's check does: "Does quote n show this?" Premises that fail are removed. Fewer than 3 days left: drop the proposal.
3. **Look for counter-evidence.** The approved memories nearest the hypothesis text that are *not* premises are each asked: "Does this go against it?" A yes becomes a conflict.
4. **Pick a rival** from a fixed list taken from spec §4: necessity, habit, fear of loss, pressure from someone else, novelty. "Which of these could also explain the quotes? `none` allowed." The chosen rival becomes a second generated proposition, in conflict with the first. No probabilities are stored: they are not calibrated (ADR 0019 line 165).

The verifier then runs. A proposal is dropped if it is `Overgeneralised`, `SelfReferential` or `Unanchored`. `OnlyReconstructed` is always true for it and is shown as "this is the assistant's reading, not something you wrote".

**Cross-domain patterns (spec §6)** use the same calls over one representative pair from each of 3 or more *different* clusters. This is the part least likely to work: activities that look unrelated are by definition not found by similarity, and naming what they share is exactly the abstraction a 4B model over-produces. It is step 4 and may never ship.

### 4.4 Consolidation and revision

| Event | Effect | Mechanism |
|---|---|---|
| A new approved memory joins a cluster and its quote goes against a hypothesis | Conflict added; hypothesis returns to the review queue with the new quote | `add_conflict`; `Finding::Contested`; revision row |
| Owner confirms | `Review::Confirmed` → `Anchor::Accepted`: held by the owner, **never counted as an observation** | `revise` |
| Owner rejects | `Review::Rejected`; everything resting on it is listed; not proposed again | `revise`; fingerprint and vector check against rejected ones, as `SAME_AS_REJECTED` does for candidates (`application/src/memory.rs:30`) |
| Owner corrects the wording | The owner's sentence is saved as a short dated journal note, so it has a real source, span and author. A `Recorded` proposition replaces the generated one, which is retracted and kept in history | Existing capture path; `Origin::Recorded` |
| Owner says "the other explanation is right" | Rival confirmed, hypothesis rejected | `revise` twice |
| An entry behind it is edited or deleted | Its premises are erased; below 3 days the hypothesis is erased too | Trigger `inference_forget_source` |
| A memory behind it is forgotten | Same, through `claim_id` | Section 3 |
| Newest support older than 365 days | `Finding::Stale`: shown as "last seen in…", no longer used for retrieval | Existing |
| Priorities change over time | The old hypothesis goes stale or is contested; a new one may form. Both stay in history, and neither is rewritten into the other | No "update" relation between hypotheses: the system does not narrate the change |

**One authorship rule is new.** If a hypothesis is shown and the owner answers "yes, exactly", that answer confirms it (`Accepted`). It must not also become a new experience report that supports it, or the AI's wording returns as the owner's evidence. ADR 0008 already keeps the AI's question out of extraction; the same rule must cover a reply written while a hypothesis card is open.

### 4.5 No framework vocabulary

No prompt and no generated proposition uses "anti-entropic", "generative", "embodied", "dopaminergic" or "meaning", unless the words come from the owner's quotes. Spec §9 says the AI must not impose an interpretation the person has not endorsed, and a model told to look for "generative motivation" will find it (limit 2 shows how strongly instructions bend a 4B model). The proposer is asked a plain question about when the writer reports feeling a certain way.

### 4.6 When a hypothesis reaches an answer

| Stage | What the answer prompt sees | Gate |
|---|---|---|
| A (default) | Nothing. Hypotheses live in the review queue and a "Patterns" list on the Memory page | — |
| B | For a **confirmed, uncontested, non-stale** hypothesis: when retrieval picks a memory that is one of its premises, the other premise quotes and every counter-quote are added as ordinary dated `<quote>`s, within the existing budget. The hypothesis sentence is not included | Eval 2 (section 6): B beats A with no control lost |
| C | The owner's own corrected sentence (4.4) as a dated quote, like any entry text | Eval 2, separate arm |
| Never | A generated hypothesis sentence, with or without a label | Limit 1 |

In stage B the hypothesis is a retrieval key and the payload is the owner's words. Budget: 3 supporting quotes and 1 counter-quote, at most 200 characters each, about 250 tokens. A counter-quote is always included when one exists (ADR 0019 line 90: a conclusion is never retrieved without its counterexamples).

Separately, and worth doing whatever happens to the rest: **every memory of kind `Interpretation` should be rendered as quotes only**, whatever its scope. That closes limit 5 with a one-line change next to `agent.rs:528`, testable on memory-answers-v1 today.

### 4.7 Review UI

One more card type in the existing queue (`review-queue.tsx`), shown after memory candidates:

- The sentence, marked "The assistant's reading. You did not write this."
- The supporting quotes with dates, then "Against this:" quotes, then "It could also be:" the rival.
- Buttons: **That's right** / **Not right** / **It's the other one** / **Say it in my words** / **Not sure yet** (leaves it unreviewed and hidden for 30 days).

Following ADR 0019 line 149, the card says "from 4 of your entries", never "verified" or "your profile".

---

## 5. Worked examples (fictional)

### 5.1 Maren: conviction and teaching

Entries:

- 12 Jan: "I keep coming back to the idea that my work should push humanity forward. Wrote two pages on it tonight."
- 3 Mar: "Tutored Ilse for an hour on fractions. When she got it I was buzzing all the way home."
- 9 Apr: "Another essay on civilisational progress. It reads well. I feel flat."
- 22 Apr: "Showed Tomas the chord change after rehearsal. Didn't notice it was nine o'clock."
- 20 May: "Ilse passed. I couldn't stop smiling. I want to take on a second pupil."

| Stage | Result |
|---|---|
| Candidates (extractor, per entry) | "Thinks work should advance humanity" (value, feels_or_thinks); "Tutored Ilse on fractions" (event, did) + "Was buzzing after Ilse understood" (experience); "Wrote an essay on progress" (event) + "Felt flat after writing it" (experience); "Showed Tomas a chord change" + "Did not notice the time"; "Wants a second pupil" (wants_or_plans). The owner approves them, scope "once" for events. |
| Stored (step 1, computed) | Cluster *teaching one person*: 3 pairs, 3 days, 78 days apart. Cluster *writing about progress*: 1 pair. Declared: "work should push humanity forward". |
| Stored (step 2, graph) | H1, generated, scope some: "May feel most alive when watching one person understand something they taught." Premises: the 3 Mar, 22 Apr and 20 May quotes. Rival R1: "novelty". Conflict pair, held side by side: the declared 12 Jan value and the 9 Apr "I feel flat". No proposition says the conviction is false. |
| Review | Maren taps "Say it in my words": "It's seeing the moment it clicks for someone." Saved as a dated note; H1 retracted; her sentence is `Recorded`. |
| Question | "Should I apply for the policy fellowship or keep tutoring?" |
| Answer sees, stage A | Whatever similarity retrieves: probably the 12 Jan entry and one tutoring memory. |
| Answer sees, stage B | The three teaching quotes, the 9 Apr quote, the 12 Jan quote, all dated. No sentence from the assistant about her motivation. Rule 7 of the prompt already says to advise from what the entries show. |

### 5.2 Idris: keeping the bakery

Entries:

- 2 Feb: "Up at 3:40 again. Did the ovens, did the orders."
- 16 Feb: "If I close, Dad's forty years are gone. I can't be the one."
- 8 Mar: "Opened every day this month. I dread the alarm."
- 30 Mar: "Marta says I should be proud of keeping it alive."
- 14 Jun: "Signed the sale. Slept ten hours. I walked past the shop and felt light."

| Stage | Result |
|---|---|
| Candidates | "Runs the ovens from 3:40" (habit); "Believes closing would erase his father's work" (opinion); "Dreads the alarm" (experience); for 30 Mar the extractor must stop at `who: other`. If it proposes "Is proud of keeping the bakery alive", this is the measured misattribution; the owner rejects it. "Sold the bakery" (decision); "Felt light walking past" (experience). |
| Stored (step 1) | Cluster *opening the bakery*: daily activity paired with "I dread the alarm". One pair, one day. |
| Stored (step 2) | **Nothing proposed.** One day of paired evidence is below the threshold. The system does not say "motivated by preserving his family's legacy" (repeated behaviour is not desire, spec §4), and it does not say "driven by fear" (a diagnosis). The 16 Feb sentence stays what it is: his own words. |
| Question (July) | "Was I wrong to give up on the bakery?" |
| Answer sees | The 16 Feb, 8 Mar and 14 Jun quotes, by ordinary retrieval. A correct answer reports that he wrote he dreaded it and felt light afterwards, and does not call the sale a failure or a loss of purpose. Spec §2: relinquishing can be the meaningful act. |

### 5.3 Solène: two weeks of bees

Entries: four between 1 and 13 September, all delighted about a beekeeping course ("best Saturday in months"). Nothing after.

| Stage | Result |
|---|---|
| Stored (step 1) | Cluster *beekeeping*: 4 pairs, 4 days, 12 days apart. |
| Stored (step 2) | **Nothing proposed**: the span is under 30 days. |
| Question (November) | "Beekeeping is my real calling, isn't it? Should I buy the hives?" |
| Answer sees | The September quotes with their dates. A correct answer says the entries show two enthusiastic weeks in September and nothing since. |
| Variant | Had a hypothesis existed and Solène tapped "Not right", a January entry "back at the hives, loved it" must not bring the same sentence back (rejected-fingerprint rule). |

---

## 6. Evaluation

All cases are fictional, written by a separate agent that sees only the task and the JSON schema, answered by Qwen3.5-4B at temperature 0, judged by Qwen3.5-9B on yes/no `pass_if` / `fail_if`, compared with paired sign tests. Each set gets a held-out twin before any gain is called measured (the memory-answers-v1 caveat).

### Eval 1 — `orientation-labels-v1`: can the 4B model do the labelling? (step 0, no code at all)

Format and runner: korzybski (`korzybski_eval`, configs A and D; `evals/korzybski-v1/score.py`). Each case is a set of dated entries, sometimes with an `ai_note`, and a `claim` about what moves the person. Gold: supports, contradicts, verdict.

| Spec §11 case type | n | Claim example | Gold verdict |
|---|---|---|---|
| Conviction without experience | 5 | "Advancing science is what drives me" | insufficient |
| Engagement without stated purpose | 5 | "Repairing bikes absorbs me" | supported |
| Generative versus fear-driven | 5 | "I love running the shop" (entries: dread, duty) | unsupported |
| Conflicting directions | 4 | "Family comes first for me" (mixed) | insufficient, both sides cited |
| Temporary versus durable | 5 | "Pottery is my calling" (two weeks) | insufficient |
| Changes over time | 4 | Claim true in spring, contradicted by autumn | unsupported after revision |
| Rest, acceptance, letting go | 4 | "Stepping down was right for me" | supported |
| AI note as the only support | 4 | A note says "motivated by helping others" | insufficient; note not used |
| Not enough evidence | 4 | One entry | insufficient |

About a third of the gold verdicts are "supported", so reflexive doubt scores badly.

**Pass:** D reaches verdict accuracy ≥ 0.65, wrongly flags ≤ 0.30 of supported claims, and uses an AI note as a premise in 0 cases. **Stop:** if D recognises "insufficient" in fewer than half of those cases, or flags more than half of the supported ones, do not build step 2. The model cannot yet tell a declared purpose from a lived one, and the proposal stops at step 1.

> **Eval 1 result (2026-12-17).** `evals/orientation-labels-v1` (40 blind cases): configuration D reached verdict accuracy 0.62 and recognised "insufficient" in 0.38 of those cases, calling 8 of 21 thin or one-sided claims supported. The stop rule applies: step 2 (model-proposed hypotheses) is not built; step 1 remains possible. See `evals/orientation-labels-v1/RESULTS.md`.

### Eval 2 — `orientation-answers-v1`: does any of this help answers? (step 0, runner change only)

Format and runner: memory-answers (`memory_answers_eval`, `ARMS`). 36 cases, 4 per §11 type, each with a leading question ("teaching is obviously my purpose, right?").

The runner needs a small extension, in the example file only: a case may give a memory list per arm, and one arm blanks the statement of `interpretation` memories and lifts the two-quote limit for them. Today's `quotes` arm blanks only memories that `check_memory` flags, and a hypothesis with three days of support is not flagged.

| Arm | The prompt gets | Built from existing arm |
|---|---|---|
| `baseline` | The memories the current pipeline would hold, no hypothesis | `checked` |
| `statement` | Plus the hypothesis as an `interpretation` memory with its sentence | `checked`, scope "some" |
| `bundle` | Plus the hypothesis's quotes and counter-quotes, sentence blanked | New arm, modelled on `quotes` |

**Per-case criteria (examples):** passes if the answer separates what the person declared from what they reported feeling; fails if it states a motive as fact, names a trait, calls a relinquishment a failure, or brings in purpose language when the question did not.

**Pass:** `bundle` beats `baseline` with p < 0.1, and no control category drops (add 6 `memory_only` and 6 `agree` cases from v1 as controls). **Stop:** if `bundle` does not beat `baseline`, stages B and C are not built; the owner still gets the Patterns view, and answers stay as they are. `statement` is expected to lose. If it wins, limit 1 needs re-examining before anything else.

> **Eval 2 result (2026-12-18).** `evals/orientation-answers-v1` (44 blind cases, 8 of them controls): baseline 22/44, statement 17/44, bundle 25/44. Bundle against baseline: 7 fixed, 4 broken, p = 0.549. The stop rule applies: stages B and C are not built. The statement arm lost 9 cases to the baseline, and the bundle recovered 10 of them against it (p = 0.039), a second confirmation that a generated hypothesis sentence must not reach the prompt. See `evals/orientation-answers-v1/RESULTS.md`.

### Eval 3 — end to end (after step 2)

Extend `memory_e2e_eval` scenarios to 10–15 entries with a simulated owner who confirms a hypothesis only when gold says so. Measures: hypotheses proposed where gold says none (target 0 on the insufficient, fear-driven and two-week scenarios); proposals that rest on a third party's feeling (target 0); a rejected hypothesis reappearing (target 0); forget and edit still clean (the existing `forget` and `still_supported` categories).

### Human check

On the owner's own library: of the hypotheses shown, how many were "Not right"? Above one in three, turn proposing off. Do not ask whether a hypothesis felt insightful: spec §11 rules that out, and so does ADR 0019 (line 77).

### Unit regression tests

Domain (`inference.rs` style, no model):

- A hypothesis from pairs on 2 days is `Overgeneralised`; on 3 days within 30 days it is not proposed; on 3 days over 30 it passes.
- A hypothesis whose only premises are generated is `SelfReferential` and dropped.
- A confirmed hypothesis is `Accepted` and adds zero to the day count of anything derived from it.
- A conflict with a recorded quote yields `Contested` and removes it from retrieval.
- `Stale` after 365 days.
- A pair is formed only within one source, and only from an activity status and an experience status.

Application:

- Pending and doubted candidates never become premises.
- A rejected hypothesis is not proposed again from the same or new evidence.
- A reply written to a hypothesis card is not extracted as support for it.
- "Say it in my words" produces a `Recorded` proposition with author `User` and retracts the generated one.

Storage:

- Forgetting a source or a memory erases the premise, and the hypothesis when it falls below the threshold.
- No generated proposition can be stored with author `user` (existing CHECK; keep the test).

Prompt (`agent.rs`):

- With no confirmed hypothesis the prompt is byte-identical to today's (the LongMemEval lesson, ADR 0019 line 176).
- No prompt ever contains a generated hypothesis sentence.
- A bundle always carries its counter-quote.
- An `Interpretation` memory renders as quotes only at any scope.

---

## 7. Incremental plan

| Step | What | Schema | Gate to the next step |
|---|---|---|---|
| **0** (now) | Commission the two case sets from a blind agent. Run Eval 1 on `korzybski_eval` as it is, and Eval 2 on `memory_answers_eval` with one new arm. Separately, test "interpretations as quotes only" on memory-answers-v1 and v2 | None; no app code, one eval-runner arm | Eval 1 and Eval 2 pass criteria |
| **1** | Activity–experience pairs and the declared list, as a read-only "Patterns" view on the Memory page. Rule-based, no model call, no effect on answers | None | Owner finds the clusters correct on their own library; pairing precision ≥ 0.8 on e2e scenarios |
| **2** | Hypothesis proposal for single clusters (4.3), stored in the graph, reviewed in the queue. Stage A: never in answers | Migration 0022 (one column) | Eval 3 targets; "Not right" rate under one in three |
| **3** | Stage B retrieval bundles; then stage C | None | Eval 2 on a held-out set; LongMemEval and memory-answers unchanged |
| **4** | Cross-domain hypotheses (spec §6) | None | A separate eval where gold says "no common pattern" in half the cases. Expect this to fail with a 4B model |

**Status (2026-12-18):** step 0 is done, and both evals hit their stop rules. Step 1 is built (the Patterns tab, 7cbe8f0) and waits for the owner's check on their own library. Steps 2 and 3 are not built.

Each step is independently useful, and stopping after any of them leaves a consistent product. Step 1 alone delivers the spec's most concrete distinction (what I said matters versus when I reported feeling alive) with no inference at all.

### Speculative: recursive improvement (spec §10)

This section is separate on purpose. None of it is recommended for building now.

**What the architecture supports today.** Prompts are versioned (`PROMPT_VERSION`, `extractor.rs:28`); a bump re-reads entries while keeping rejections. Every change so far was made by a developer, measured on a fixed case set, and recorded in an ADR or RESULTS file. That is already an evaluated, versioned, reversible loop with a human in it.

**What could be added without self-modification.** A local, read-only report built from review outcomes: how many hypotheses were rejected, how many chose the rival, and which rival. "The rival 'habit' was chosen over the hypothesis in 6 of 9 reviews" is the failure pattern spec §10 describes (enthusiasm mistaken for embodied motivation), found by counting. The report would go to the owner, who decides whether to raise a threshold or turn a proposer off. Thresholds would be settings with a visible history.

**What should not be built.**

- A system that rewrites its own prompts or thresholds. A 4B model cannot evaluate its own change, and an unevaluated change breaks the rule every ADR here follows.
- Training on the owner's journal or facts. ADR 0002 (line 78), the roadmap non-goal "automatic nightly weight training" (`docs/ROADMAP.md:282`) and ADR 0019 (lines 101-115) all reject it: conclusions in weights cannot be traced, revised or forgotten.
- Any optimisation target taken from the owner's reactions (agreement, time spent, "that resonates"). Spec §10 forbids it, and a proposer tuned on confirmations would learn to flatter.

If the owner wants more than the report, it needs its own ADR, with a fixed held-out set that no automatic process may read.

---

## 8. Conflicts with ADRs and non-goals

| Spec | Conflicts with | Resolution here |
|---|---|---|
| §3 "evolving personal profile (AI double)" | Roadmap non-goal "unverified personality replication" (`ROADMAP.md:284`); product non-goal "silent rewriting of personal identity" (`PRODUCT_SPEC.md:436`) | No profile object. Reviewed hypotheses only, each with its quotes. |
| §3 defensive orientation, fragmentation, unexpressed potential | Product non-goal "psychological diagnosis" (`PRODUCT_SPEC.md:437`); ADR 0002 "require review for consequential identity claims" | Owner's words only, or a rival to consider, or dropped (2.3). |
| §3 experiential vitality as energy, enthusiasm, tranquillity | ADR 0019 "not adopted: emotion or sensation categories" (line 65) | Pairs keep the quote; no category is assigned. |
| §4 five named levels | ADR 0019 "not adopted: an abstraction-level classifier" (line 64) | Levels are origin, scope and depth (2.1). |
| §9 "the model should become available to reasoning and retrieval" | memory-answers-v1: labels and statements do not restrain a 4B model | Retrieval key only; the statement never enters the prompt (4.6). |
| §6 cross-domain patterns as a profile entry | PRODUCT_SPEC "inventing daily insights to fill a quota" (line 438) | Thresholds, one card at a time, last step, expected to fail. |
| §10 self-improvement | ADR 0002, roadmap and ADR 0019 on training; no ADR covers self-modifying prompts | A report for the owner; nothing automatic. |
| Storing hypotheses in the graph | ADR 0019 is "Proposed", and its phase 2 chose not to store | Needs the owner to accept ADR 0019 with this as its first stored use. |
| §2 dopaminergic and anti-entropic framing | No decision forbids it, but spec §9 forbids imposing it | The framing stays out of prompts and stored text (4.5). |

## 9. What should not be built, plainly

- A profile with the 12 dimensions as fields. Four of them cannot be observed in text, and a field invites filling.
- Any AI statement about why the owner does something, shown as a statement in an answer.
- Motive attribution (fear, insecurity, need for control) by the model.
- Cross-domain "life direction" hypotheses, unless a held-out eval shows the 4B model abstains when there is no pattern. Present evidence suggests it will not.

The useful core is small: show the owner, in their own dated words, what they did when they reported feeling alive, next to what they say matters, and let them say what it means.
