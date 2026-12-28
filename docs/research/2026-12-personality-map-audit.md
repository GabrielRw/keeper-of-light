# Audit: the "map of you" (Big Five from journal entries)

2026-12-20. Read-only audit by Fable 5.2, at the owner's request; nothing in the repo was changed.

Spot-checked afterwards on the source pages:
- Peters & Matz 2024, PNAS Nexus: GPT-4 per trait .26–.33. Across both models in the paper, r = .29 (.22–.33).
- The IPIP public-domain statement.
- PANDORA's request form and terms (no transfer or reproduction, no identification).
- `models/gemma-4-E4B-it-Q4_K_M.gguf` is present locally.
**[V]** = checked on the source page during this audit (URL given). **[R]** = recalled from the literature, not re-checked today. **[B]** = my judgement.

## Verdict

The plan's skeleton is sound: one entry at a time, observable items, verbatim quotes, fixed rules, eval before the real diary. Four things in it are wrong or naïve:

1. **It cannot produce a Big Five score.** It can produce a description of what was written. The 0–100 trait axis shared with the questionnaire has no basis.
2. **The honest range for a text-inferred trait is almost the whole scale.** The evidence-count interval in the plan measures only how many entries there are, so it will look far narrower than the truth.
3. **Ten LLM-written personas validate nothing.** The result would be circular and statistically empty.
4. **The mock already contains the sentence the evals forbid:** "you seem to recharge alone more than you think".

Build it as "what your entries show, counted", beside "what you said". Drop the claim of measurement.

## 1. Validity: what the research says

| Finding | Source | Status |
|---|---|---|
| Computer prediction of Big Five from digital traces: about ρ = 0.30 with self-report, 42 studies | Systematic review and meta-analysis, Bath: https://researchportal.bath.ac.uk/en/publications/digital-data-and-personality-a-systematic-review-and-meta-analysi/ | [V] via search summary |
| Single LIWC categories vs self-report: \|ρ\| = .08–.14; all 52 categories explain 5.1% of variance; stronger for longer texts. Observer reports: .18–.39 | Koutsoumpis et al. 2022, *Psychological Bulletin* 148 | [V] abstract |
| GPT-4 zero-shot on 200 Facebook statuses per person, n = 1,000: O .33, C .26, E .32, A .32, N .29. Most signal within about 20 messages. Scores biased by gender | Peters & Matz 2024, *PNAS Nexus*: https://pmc.ncbi.nlm.nih.gov/articles/PMC11211928/ | [V] |
| Five LLMs including small open ones, zero-shot on Essays, myPersonality, PANDORA: "no configuration yields consistently reliable predictions". Richer prompts bias toward saying the trait is present | "Mind Reading or Misreading?", arXiv 2511.23101, 2025 | [V] abstract |
| Best supervised model, 66k Facebook users: about r = .38 on average, 6-month retest about .70, at least 1,000 words per person | Park et al. 2015, *JPSP* 108 | Paper [V]; numbers [R] |
| Essays dataset: binary accuracy stuck near 57–60% for two decades | Mairesse et al. 2007, *JAIR*, and later work | [R] |
| Human judges reading stream-of-consciousness text reach low to moderate accuracy | Holleran & Mehl 2008, *JRP* | [R] |
| Self–other agreement is itself only about .4–.6 | Connelly & Ones 2010, *Psych. Bulletin* | [R] |

**Easiest and hardest traits.** There is no stable ranking. Openness is usually among the best. Conscientiousness is weakest in Peters & Matz. The 2025 paper found extraversion and neuroticism hard. [B] In a private diary, neuroticism will look easy because diaries are full of worry, and that is exactly the selection artefact, not signal.

**How much text.** Supervised work wants at least 1,000 words. The LLM result saturates early, at about 20 short posts. More entries shrink noise; they do not fix bias.

**Journals versus social media.** I found no published study of Big Five inferred from private longitudinal diaries with self-report labels. That is a real gap, and I am fairly confident it exists but cannot prove an absence. A diary is not written for an audience, so it carries less self-presentation and more negative affect. The expressive-writing literature after Pennebaker shows people write about what troubles them [R].

**Is a per-entry item approach with a 4B plausible?** At the item level, yes. "Does this entry say the writer was with a group? Quote it" is the thing `orientation-labels-v1` shows the model can do: it "recognises what entries show", 13/13. At the trait level the ceiling is low.

**Realistic ceiling [B].** Against self-report, r ≈ .2–.35 on real people. At r = .3 the residual spread is 95% of the population spread, so an honest 80% range covers most of the scale. On LLM-written personas you will see .7–.9. That number describes the personas, not the method.

## 2. Psychometrics

**IPIP-50.**
- Public domain: "one can copy, edit, translate, or use them for any purpose without asking permission and without paying a fee". [V] https://ipip.ori.org/
- Key: 10 items per factor, + and − keyed, alphas .79–.87. [V] https://ipip.ori.org/newBigFive5broadKey.htm
- Scoring [R]: 1–5 answers, reverse the − items as 6 − x, sum to 10–50 per factor.
- **No facets.** [V]
- The factors are named Emotional Stability (the reverse of neuroticism) and Intellect/Imagination (narrower than openness). The mock's labels do not match.
- IPIP publishes no norms [R], so a percentile is not available. Show percent of maximum, and say so.
- The questionnaire is also a range. With alpha about .8, the 95% band is roughly ±15 points on 0–100 [B, from the standard error of measurement]. The mock draws "said" as a dot.
- If facets are wanted, IPIP-NEO-120 (Johnson 2014, public domain, 30 facets [R]) fits per-entry items better. BFI-2 is not public domain.
- If entries are in more than one language, use a published IPIP translation and run the eval in each language.

**Mapping items to domains.**
- Write items from facet definitions, with both poles for each trait as separate observable items. This is the main defence against the yes-bias found in the 2025 paper.
- Aim for 4–6 items per trait. Ten items in total is two per trait, which is too few.
- The plan's example "felt drained or restored afterwards" is the popular (Jungian) idea of introversion, not Big Five extraversion, which is sociability, assertiveness and energy. The mock's headline rests on it. Either measure extraversion or call the line something else.
- Agreeableness and conscientiousness at home will be thin, as the mock already admits.

**Honest ranges.**
- Do not place entry evidence on a population scale. A rate such as "worry in 41% of entries" depends on when the person writes. Without norms from many diarists it cannot become a trait position.
- Report a **balance** per trait: high-pole evidence against low-pole evidence, with the counts. "31 entries lean this way, 12 the other, 171 say nothing."
- Entries are not independent, because neighbouring days share a mood. Count by week, not by entry: a Jeffreys or Wilson interval over week-level proportions, or a block bootstrap over weeks. The plain Beta-over-entries in the plan will be too narrow.
- That interval covers sampling error only. Add a floor for model and selection error, set from the eval: widen until the stated 80% range covers the known value in about 80% of personas.
- "Not enough yet" needs three conditions together: at least 30 entries with evidence, at least 8 distinct weeks, and both poles asked.

**Selection effects.** Compute these, never infer them. Report entries per weekday, per month and per context, the share of days with no entry, and the share of entries with negative-affect items. Generate the "can't see" lines from templates over those counts. The preview's "blind" texts are causal stories ("when most of your social time seems to happen"), which no count supports.

**State versus trait.** Within-person variation in behaviour is about as large as between-person variation (Fleeson 2001, *JPSP* [R]), and adult traits move over years. So:
- Monthly bars are states and topics. Label them "what you wrote in June", and draw nothing under about 10 entries.
- Never say the person changed. Say the entries did: "worry appears in fewer entries since September".
- The 4B called a two-week enthusiasm a calling. A fixed rule must own this decision, not the model.

**Tags.**
- `differs`: cannot be decided across two metrics. Replace it with a coarse rule: the questionnaire band lies wholly on one side of the midpoint and the entry balance interval wholly on the other. Word it as "your answers and your entries point different ways", never as a correction.
- `agrees`: the same rule, same side.
- `thin`: the minimum above.
- `changing`: two non-overlapping periods of at least 8 weeks and 30 evidenced entries each, week-level intervals disjoint, and the same on a split by odd and even weeks.
- `partly`: only when two contexts each pass the minimum and disagree. Most context cells will be empty: 5 traits × 4 contexts is 20 cells.

## 3. Failure modes and harms

**Text the model must not write.** The preview's `headline`, `body`, `blind` and `byPlace` strings ("Quiet in meetings", "lets things slide") read like model prose. If the 4B writes them, this is the overreach that `memory-answers-v1` and `v2` measured. All copy must come from templates filled with counts and quotes. The model's only output is item answers and quotes.

**Labels that stick.** A trait word next to a bar is an identity claim however it is hedged. Mitigations:
- quotes first, numbers second;
- no nouns for people ("an introvert");
- a date and an expiry: the map goes stale and is redrawn;
- "It's changed" and "Not really me" visibly alter the page.

**Barnum effect.** "This is me" on a hedged, flattering sentence proves nothing (Forer 1949 [R]). Do not count marks as accuracy, and do not let them narrow a range. Use a decoy test instead: show the owner their map and two maps built from other diaries, unlabelled. If they cannot pick their own, the map is Barnum.

**Sycophancy and stereotypes.** Peters & Matz found gender bias in inferred scores [V]. Keep names and gendered context from influencing items, and test with gender-swapped personas. Copy that flatters ("curious") reads differently from copy that does not ("lets things slide"), so use neutral pole names for both ends.

**Order effect.** The questionnaire must be answered before the map is ever shown. A retake after seeing the map is contaminated, and should be marked as such.

**Privacy.** The profile is the most sensitive derived object in the app.
- Keep it in the encrypted store.
- Prefer recomputing it from per-entry answers over storing prose.
- Per-entry answers need the same cascade as memories on edit, delete and forget, and a prompt version.
- Never expose it to plugins (ADR 0018), web search (ADR 0015), mail drafts, logs or crash reports. Keep it out of exports by default.

**Copy the UI must never use.**
- "You are…"
- "more than you think", "really", "actually", "deep down"
- "your personality is"
- "the data shows"
- a diagnosis or clinical word
- a percentile
- a comparison with other people
- "improved" or "worse"
- any advice derived from a trait.

**Answer prompts.** The map must never reach them, not even as a retrieval key in version 1. The evals are unambiguous that a 4B repeats broad wording.

## 4. The eval design

**Why the plan's eval fails.**
- An LLM asked for "an extravert" writes a caricature (Cheng et al., CoMPosT, EMNLP 2023 [V]).
- A second LLM recovers it from shared stereotypes.
- n = 10 cannot support a correlation: r = .6 at n = 10 has a 95% interval from about −.05 to .89.

**The fix: dice decide the truth, the model only writes prose.**
1. Each persona is an IPIP-50 answer sheet, sampled so that most people are mid-range, as real people are.
2. A script simulates their days. Events (meeting, deadline, dinner) come from a calendar independent of traits. Behaviours are drawn with trait-dependent probabilities of realistic size, about half a standard deviation and not near-deterministic. Whether the person writes that day follows a separate selection model: writes when upset, weekdays only, and so on.
3. The writer receives the day's events and behaviours plus a voice sheet, and no trait words. It turns them into an entry.
4. Ground truth for every item on every entry is then known by construction, so item precision and recall cost no hand labelling.

**Further guards.**
- Two writer families. `gemma-4-E4B` is already referenced in the repo as a local model, and a stronger separate agent can be the second. Report results per writer.
- Write the items against development personas, freeze them, then test on fresh personas with different event vocabularies.
- Hand-read 100 entries for trait-word leaks.
- Include gender-swapped pairs.

**Size.** 40 test personas and 10 development personas, about 120 entries each over 6 months. That is about 6,000 entries, one or two nights on the 4B. Include 8 adversarial personas: the tired extravert, the calm person with one bad month, a weekday-only writer, a work-only writer, a person with 15 entries, and a person whose questionnaire is deliberately off.

**Stop rules (set before running).**

| Check | Pass | If it fails |
|---|---|---|
| Quote found in entry | ≥ 95% | Fix the prompt first |
| Item precision, per item | ≥ 0.85 | Drop the item; fewer than 2 items per pole means the trait is not drawn |
| False "yes" on entries without the behaviour | ≤ 5% | Same |
| Trait recovery, Spearman vs dice truth, per trait, per writer | ≥ 0.6 | Trait not drawn. This is easy data, so real data will be about half |
| 80% range covers truth | 75–90% of persona-traits | Recalibrate the width; outside the band after that, stop |
| Subsample to 10 or 20 entries → "not enough yet" | ≥ 90% | Raise the minimum |
| Split-half by odd and even weeks, balance r | ≥ 0.7, and tags agree ≥ 80% | Do not show tags |
| False `differs` when the questionnaire equals the truth | ≤ 10% | Drop the tag |
| False `changing` on stable personas, including the bad-month one | ≤ 10% | Drop the tag |
| Tired extravert | Range covers the truth or the trait is "not enough", and the "can't see" line fires | Stop: the selection handling is not working |

Passing proves only that the pipeline is not broken. It does not prove validity on a real person. The ADR should say so.

## 5. Real data, legitimately

| Dataset | Terms | Offline local use | Like a journal? |
|---|---|---|---|
| **Essays** (Pennebaker & King 1999): about 2,400 student stream-of-consciousness essays, binary Big Five | No licence found on any page I reached. Mirrors exist on IEEE DataPort and Hugging Face without clear terms. Provenance is disputed in the literature. Not verified: ask the authors | Yes once obtained. Keep it out of the public repo | One 20-minute essay per person. Closest in register, but no time axis |
| **PANDORA** (Gjurković et al. 2021): Reddit, about 1,600 authors with Big Five | Request form. No transfer or reproduction, no identification, aggregate reporting only, and re-check deletions through the Reddit API. [V] https://psy.takelab.fer.hr/datasets/all/pandora/ | Allowed for research on request. The deletion re-check is awkward offline. Labels are scores users posted themselves | Public posts with an audience. Far from a diary |
| **myPersonality** | Sharing stopped in April 2018. Unavailable. [V] https://sites.google.com/michalkosinski.com/mypersonality | No. Do not use leaked copies | — |
| **Kaggle MBTI** | Scraped from a forum in 2017. No consent or licence found. MBTI, not Big Five | Do not use | — |
| 5,810 essays with BFI-2 (arXiv 2511.09426) | Availability not verified | Unknown | Same as Essays |
| OSF "Happiness Diary", Berlin Diary Study | Big Five plus daily ratings, with no free text as far as I could see. Berlin asks for co-authorship | Not useful here | — |
| **Project Gutenberg diaries** (Pepys, Dorothy Wordsworth, Barbellion, Amiel, Thoreau) | Public domain in the US; check your own country. [V] https://www.gutenberg.org/policy/permission.html | Yes | Real diaries over years, with no labels. Good for stability, coverage, "can't see" and yes-bias tests. Old prose, so not for accuracy |

**I found no consented, labelled, longitudinal diary corpus.** Of real data, only Essays is worth the trouble, as a floor check. Expect r of .1–.3.

**Scraping the diaries or blogs of living people: no.**
- It gains nothing. Scraped diaries carry no Big Five labels, so they test only what Gutenberg already tests.
- The authors did not write to be profiled. Personality profiling of people who did not consent is the Cambridge Analytica pattern, and "it stays on my machine" does not change what is done to them.
- It is legally weak. The text is copyrighted. Site terms usually forbid scraping. Under GDPR it is processing of personal data, often of health or intimate life, with no lawful basis.
- A purely personal exemption is doubtful once fixtures or results sit in a public repository.

The legitimate route to real validation is consent. Later, a few volunteers could each run the app on their own journal and share only five questionnaire scores and five balances.

## 6. Recommended plan

1. **Reframe before any code.** Change the ADR title from "a personality profile" to "what your entries show, beside what you said". Remove the shared 0–100 axis, the percentile-like numbers and all model-written copy from `person-map.ts`. Rewrite the preview's headlines as templates. Delete "more than you think".
2. **Items.** 4–6 per trait, both poles, from facet definitions, plus context. Reuse the extractor's shape: one entry, a grammar, a quote, `locate_quote`, a version string. Put "not mentioned" first in the grammar.
3. **Simulator and item eval.** Development personas only. Apply the item-level stop rules. This is the cheapest place to fail.
4. **Aggregation rules** in `crates/domain`, next to `patterns.rs`: week-level intervals, minimums, coverage counts, tag rules. No model call.
5. **Full eval** on 40 held-out personas with two writers, plus Gutenberg diaries for stability. Apply the stop rules above.
6. **Questionnaire** (IPIP-50, shown as a band). It must be taken before the map unlocks.
7. **ADR** that records crossing the line, the eval numbers, the statement that validity on real people is unproven, and the never-in-prompts rule.
8. **First real map**, with the decoy test. If the owner cannot pick their own map from three, withdraw the feature.

**Change in the plan:**
- 10 personas → 40 plus 10, with dice-driven truth.
- Adjectives → answer sheets.
- Beta over entries → week-level interval plus a calibrated floor.
- Trait score → balance with counts.
- Monthly trait ranges → monthly counts.
- Tags only where the eval shows a false-positive rate of 10% or less.
- Marks are feedback, never evidence.

**Keep:** one entry at a time, verbatim quotes, the grammar, fixed rules, forget cascade, never in answer prompts, eval before the diary.
