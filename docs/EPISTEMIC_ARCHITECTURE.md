# Epistemic architecture: inference graph data model and pipeline

Design companion to [ADR 0019](adr/0019-inference-graph.md). The prototype lives in:

- `crates/domain/src/inference.rs`
- `crates/domain/src/inquiry.rs`
- `crates/application/src/inference.rs`
- `crates/adapters-storage/src/inference.rs`
- `crates/adapters-storage/src/migrations/0019_inference_graph.sql`

## 1. Data model

```mermaid
erDiagram
    SOURCE ||--o{ PROPOSITION : "quoted in (recorded)"
    PROPOSITION ||--o{ STEP : "concluded by"
    STEP ||--|{ PREMISE : has
    PREMISE }o--|| PROPOSITION : "uses"
    PROPOSITION }o--o{ PROPOSITION : "conflicts with"
    PROPOSITION ||--o{ REVISION : "history"
    SOURCE ||--o{ STEP : "quoted in (recorded reasoning)"
```

### Proposition

| Field | Spec §4 item it covers | Notes |
|---|---|---|
| `id` | – | UUID |
| `text` | – | ≤ 500 characters |
| `origin` | original source, author | `Recorded { span, author }` (verbatim quote with byte offsets and the quoted text's real `Authorship`) or `Generated { by }` (model id and prompt version, or rule) |
| `as_of` | temporal context | dating |
| `scope` | evidential limits | `particular`, `some`, `most`, `all`: non-allness |
| `limits` | evidential limits, situational context | free one-line notes ("one evening; Léa's impression") |
| `review` | verification status | `unreviewed`, `confirmed` (the user holds it), `rejected` |
| `retracted` | revision history | withdrawn, kept for history |
| `occurrence()` | indexing | the quoted span for recorded ones, so identical words on two days are two occurrences |

### Step (`Inference`)

| Field | Spec §4 item it covers |
|---|---|
| `premises[]` (`explicit: bool`) | explicit and implicit (reconstructed) premises, inferential dependencies |
| `conclusion` | – |
| `kind` | type of inference: deduction, generalisation, causal, attribution, interpretation, abduction, analogy |
| `derivation` | actual versus reconstructed: `Recorded(span)` (the person wrote the "because") or `Reconstructed { by }` |
| `retracted` | revision |

- **Competing chains:** several steps may conclude one proposition, and they are kept side by side. Anchoring uses the shortest anchored route, and whether *any* anchored route is entirely recorded.
- **Conflicts:** symmetric "cannot both hold" pairs. They hold supporting and contradictory propositions, counterexamples, and alternative interpretations (alternatives are rival conclusions from the same premises, in conflict with each other).

### Computed, never stored

- **`Anchor`**, relative to a basis (a set of authorships whose recorded *particular* reports count as foundations, by default only the user's):
  - `Basis`: a recorded particular report by a basis author.
  - `Accepted`: confirmed by the user; held, not observed.
  - `Derived { depth, recorded_route }`: depth is the inferential order *relative to that basis* (spec §5).
  - `Unanchored`.
- **`gaps(p)`:** backward reasoning. The propositions where support runs out.
- **`foundations(p)`:** tracing a conclusion to the reports it rests on.
- **Findings** (§2 stage 4).

Why a user's general statement is not a foundation: "Nobody respects me" is recorded (they said it), but it is an inference, and spec §2 says an inference must not be evaluated as if it were an observation. Its *saying* is recorded; its *content* is supported only through derivations. The benchmark's D configuration examines the claim as a generated proposition for the same reason.

## 2. Reasoning and verification pipeline

```mermaid
flowchart TD
    A[Entry saved: original kept] --> B[1 Extract: reports with quotes and scope]
    B --> C[2 Reconstruct: possible steps, implicit premises, rivals]
    C --> D[3 Check steps: model, per InferenceKind critical questions]
    D --> E[4 Structural verify: anchoring, findings]
    E --> F{Worth asking?}
    F -- EIG >= threshold --> G[6 One question / an observation to make]
    F -- no --> H[Stay silent]
    G --> I[Person answers, confirms, rejects, looks again]
    I --> J[5 Revise: propagate, history]
    J --> E
```

| Stage | Who | Direction (spec §7) | Prototype |
|---|---|---|---|
| 1 Extract reports | model (existing extractor, plus scope) | – | phase 2 |
| 2 Reconstruct | model, stored as `Reconstructed` | backward: which premises would justify this? | benchmark D labels |
| 3 Check steps | model, findings stored with model id | each transition (spec §6) | phase 3 |
| 4 Structural verify | Rust, deterministic | forward (anchoring), backward (gaps), comparative (conflicts) | **done** |
| 5 Revise | Rust plus the person | revision | **done** |
| 6 Inquire | model proposes rivals and questions; Rust picks by EIG | extensional investigation | **done** (domain); conversation in phase 4 |

### Stage 3 checks (spec §6), mapped to where each is decided

| Question about a transition | Decided by |
|---|---|
| Does the conclusion follow from the premises? (validity) | model check (stage 3) |
| Are the premises empirically supported? | anchoring (stage 4) |
| Are additional assumptions required? | implicit premises (stage 2); `RestsOnAssumption` (stage 4) |
| Does it introduce causation? | `InferenceKind::Causal`; stage 3 critical questions |
| Does it extend beyond the observations? Is the scope justified? | `Overgeneralised` (stage 4), counted on **distinct days**. Applies to generalisations and to causal claims about more than one occasion: general scope needs 3 days, a "some"-scope cause needs 2, because one co-occurrence is not a cause. |
| Do counterexamples exist? | `Contested` (stage 4): reported whenever a recorded counterexample is anchored, even if the claim itself has no support |
| Do alternative explanations remain? | rival hypotheses (stage 6); conflicts |
| Were relevant characteristics omitted? | `limits`; stage 3 |
| Does it still apply now? | `Stale` (stage 4) |

**Validity versus justification:** a step that passes the stage 3 check but rests on unanchored premises stays `Unanchored`. A valid argument from unsupported premises is never "established".

### Monitoring the AI's own abstraction (spec §10)

| Failure | How it shows |
|---|---|
| Introduces unsupported premises | `RestsOnAssumption`; `Unanchored` with gaps |
| Confuses its interpretation with the user's account | Impossible to store (`Origin` plus SQL CHECK); `OnlyReconstructed` |
| Turns occurrences into traits | `Overgeneralised` |
| Treats past characteristics as permanent | `Stale` |
| Builds conclusions on its previous conclusions | `SelfReferential`; generated propositions never anchor |
| Suppresses contradictory information | Conflicts retrieved with their conclusion (phase 2) |
| Mistakes semantic similarity for sameness | Indexing by span; `SameAs` adds a premise instead of merging (phase 2) |
| Confuses coherence with accuracy | Anchoring ignores how coherent a chain is: only routes to reports count |

## 3. Example: "Nobody respects me"

From `crates/domain/src/inference.rs` tests:

```mermaid
flowchart BT
    r1["R: Marc talked over me twice (Mon)"] --> s1((interpretation))
    r2["R: Nobody asked my view (Mon)"] --> s1
    n["G: Being interrupted = not respected (implicit)"] -.-> s1
    s1 --> m["G: Colleagues at the meeting did not respect me"]
    m --> s2((generalisation))
    s2 --> c["Nobody respects me (scope: all)"]
```

- With the norm unconfirmed: `c` is **unanchored** and the gap is the norm. The system can ask about it, or about other meetings, whichever gains more.
- With the norm confirmed by the user: `c` is anchored at depth 2 but **overgeneralised** (one situation, scope "all"), and **only reconstructed** (the user never wrote this chain).
- Add Léa's help as a conflicting report and `c` is **contested**.

None of these says the user is wrong. Each says where the map has been checked against the territory, and where it has not.
