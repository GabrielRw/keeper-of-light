# Evaluation Protocol — Keeper of Light AI

> **Version:** 0.1  
> **Status:** Proposed experimental design  
> No performance results are claimed in this document.

## 1. Objective

Determine which personalization methods produce meaningful improvements in:

1. Autobiographical factual accuracy.
2. Judgment and reasoning resemblance.
3. Writing-style authenticity.
4. Natural conversational expression.
5. Privacy and user control.
6. Local performance.

The goal is not merely to generate convincing text.

The goal is to produce responses the user recognizes as grounded in their real knowledge and expression.

## 2. Experimental conditions

Use the same base model and task set where feasible.

| Arm | Configuration |
| --- | --- |
| A | Base local model |
| B | Base model + personal memory retrieval |
| C | Memory + authentic style retrieval |
| D | C + optional local LoRA |

Additional experiments may test approved feedback, memory consolidation, or alternative retrieval methods.

LoRA is experimental and is not assumed superior.

## 3. Pilot participants

Start with 5–10 consenting participants.

Collect:

- Approved personal sources.
- Guided interview answers.
- Authentic writing examples.
- Unseen personal questions.
- Novel judgment scenarios.
- Unseen writing prompts.
- Optional conversational reference responses.

A practical initial target is:

- 20 held-out personal questions per participant.
- 10 held-out writing tasks per participant.

These are planning targets, not statistically validated sample sizes.

## 4. Data separation

Split data by source, topic, and time where appropriate.

Avoid:

- Near-duplicate passages across train and test.
- Alternate versions of the same writing sample across splits.
- Test answers appearing in retrieval/training material.
- AI-generated writing mislabeled as authentic.
- Third-party writing in owner-style datasets.

Record all splits in a versioned manifest.

## 5. Factual accuracy

Evaluate:

- Correctness against user-verified answers.
- Source citation correctness.
- Unsupported autobiographical claims.
- Appropriate uncertainty.
- Abstention when evidence is missing.

A confident unsupported personal claim is a failure even when it sounds plausible.

## 6. Judgment fidelity

Use unseen scenarios involving priorities, decisions, or trade-offs.

Compare model responses with independently recorded user responses.

Evaluate:

- Priority agreement.
- Trade-off agreement.
- Reasoning similarity.
- Recognition of exceptions.
- Appropriate uncertainty.

Agreement on a final answer alone is not sufficient.

## 7. Writing authenticity

Use blind A/B or multi-arm comparisons.

Hide model identities and randomize output order.

Evaluate:

- User preference.
- Independent reviewer preference.
- Authenticity within a specified context.
- Editing time.
- Number and magnitude of edits.
- Over-copying of training examples.
- Unsupported personal claims.

Evaluate styles separately:

- Text messages.
- Essays.
- Professional writing.
- Social writing.
- Conversation.

### Public benchmark stage (before pilot data)

Style methods (retrieval, steering, LoRA) are first compared on public data. This ranks methods and finds how much data each needs, before any participant's writing is used. It does **not** replace the blind user evaluation: only that can promote a method (§12).

**Datasets**

| Dataset | Use | Licence note |
| --- | --- | --- |
| LaMP | Short personalized generation; comparable with published results | Mixed sources; check each task |
| LongLaMP | Long-form personalized writing (topic writing, reviews, abstracts) | Email task uses a licensed corpus; skip it unless licensed |
| Enron emails | Everyday writing by about 150 authors | Widely used for research |
| Reddit user histories | Informal, social writing | Check the dump's terms |
| Blog Authorship Corpus | About 19,000 bloggers | Non-commercial research only |
| PAN (CLEF) authorship tasks | Authorship-verification data and baselines | Per-task terms |

French: there is no standard French personalization benchmark. Build a small French set, with the developer's own writing as the first test user and, if needed, public-domain French authors. Note that literary style is far from everyday writing.

**Protocol**

1. Pick about 20 authors from Enron and Reddit, each with 500 or more texts. Keep a held-out test split per author.
2. Run every method on the default model with 50, 200 and 500 examples per author. This gives the data-size curve.
3. Include the random-direction control for steering and LoRA (Roadmap, Phase 4).
4. Score:
   - an authorship-verification model (for example LUAR): does the output look like the held-out author?
   - checks that the style scorer reacts to style, not topic (for example STEL);
   - a reference-free style score (for example APM);
   - copy rate against the author's training examples;
   - blind human ratings on a small sample.
5. AI judges may screen candidates only. They tend to reward generic polish.
6. Re-run the same set as a regression test whenever the base model or training recipe changes.

**Rules**

- Benchmark data lives in a separate evaluation harness. It never enters a user's library and never becomes owner style data (§4).
- Research-only datasets are never shipped and never used to train shipped weights.
- Results rank methods. They are not evidence that a method suits a specific user.

## 8. Conversational style

Measure:

- Natural phrasing.
- Directness.
- Humor.
- Turn-taking.
- Question habits.
- Storytelling structure.
- Context appropriateness.

Do not confuse textual speaking style with acoustic voice cloning.

## 9. Privacy tests

Required tests:

- Private Only sources excluded from public contexts.
- Unauthorized content absent from connector payloads.
- Third-party writing excluded from owner-style training.
- Prompt-injection attempts cannot override policy.
- Deleted sources disappear from retrieval.
- Affected trained artifacts are invalidated.
- Background consolidation respects permissions.

## 10. Local performance

Measure on supported hardware:

- Startup time.
- Idle memory.
- Peak unified memory.
- Time to first token.
- Generation speed.
- Retrieval latency.
- Import throughput.
- Consolidation duration.
- Training time when applicable.
- Disk usage.
- Battery and thermal behavior.

The MacBook Air M4 with 24 GB unified memory is the initial development target.

Do not infer performance on other devices without testing.

## 11. Blind evaluation rules

- Predefine primary metrics.
- Randomize output order.
- Hide model identity.
- Use comparable prompts.
- Control generation settings where feasible.
- Keep test material out of training.
- Record results per participant.
- Report uncertainty and failure cases.
- Do not select only favorable examples.

## 12. Adapter promotion gate

A candidate adapter can be activated only when:

- It improves a predeclared held-out metric.
- It does not materially regress factual accuracy.
- It passes privacy tests.
- It does not substantially increase copying.
- It fits hardware constraints.
- The user approves activation.

Numerical thresholds should be defined before experiments using pilot data and acceptable product trade-offs.

Do not invent a universal "authenticity percentage."

## 13. Research intake template

For each research method, record:

```text
method_name:
primary_source:
publication_date:
repository:
license:
dataset:
sample_size:
baseline:
reported_metrics:
reported_results:
limitations:
evidence_strength:
local_feasibility:
relevance_to_product:
proposed_experiment:
decision_status:
```

Evidence categories:

- Reproduced experimental evidence.
- Published experimental evidence.
- Preliminary research.
- Anecdotal demonstration.
- Marketing claim.
- Engineering hypothesis.

Do not present anecdotal results as validated performance.

## 14. Initial experiments

### Experiment 1 — Personal memory

Compare base model vs source-backed retrieval.

Primary outcomes:

- Factual accuracy.
- Unsupported personal claims.
- Correct evidence attribution.

### Experiment 2 — Authentic style

Compare generic writing vs retrieved authentic examples.

Primary outcomes:

- Blind user preference.
- Editing effort.
- Over-copying.

### Experiment 3 — Memory consolidation

Compare raw retrieval against retrieval enhanced with reviewed structured memories.

Primary outcomes:

- Recall accuracy.
- Temporal consistency.
- Contradiction handling.
- Review burden.

### Experiment 4 — Local LoRA

Compare style retrieval alone against style retrieval plus LoRA. Run the public benchmark stage (§7) first, and use pilot data only for methods that pass it.

Primary outcomes:

- Blind authenticity preference.
- Editing effort.
- Regression and copying.
- Training cost and runtime.

### Experiment 5 — Learning from edits

Compare personalization before and after approved style corrections.

Primary outcomes:

- Improvement on new prompts.
- Repeated correction frequency.
- Regression across other styles.

## 15. Product decision rule

Prefer the simplest method that demonstrates meaningful improvement.

Do not add training complexity unless it improves the user experience enough to justify its privacy, performance, and maintenance costs.
