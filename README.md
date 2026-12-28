<p align="center"><img src="docs/assets/logo.png" alt="Keeper of Light AI" width="128"></p>

<h1 align="center">Keeper of Light AI</h1>

<p align="center"><strong>How much can a small model on a laptop truthfully know about one person?</strong><br>
A private journal for macOS, and the 22 experiments that decided what it is allowed to say.</p>

<p align="center">
  <img alt="Version" src="https://img.shields.io/badge/version-0.1.9-2ea44f?style=flat-square">
  <img alt="Licence" src="https://img.shields.io/badge/licence-Apache--2.0-blue?style=flat-square">
  <img alt="macOS" src="https://img.shields.io/badge/macOS-Apple_Silicon-000000?style=flat-square&logo=apple&logoColor=white">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-hexagonal-B7410E?style=flat-square&logo=rust&logoColor=white">
  <img alt="Tauri 2" src="https://img.shields.io/badge/Tauri-2-24C8DB?style=flat-square&logo=tauri&logoColor=white">
  <img alt="Local models" src="https://img.shields.io/badge/models-run_locally-6f42c1?style=flat-square">
  <img alt="Encrypted" src="https://img.shields.io/badge/storage-SQLCipher-555555?style=flat-square">
</p>

<p align="center">
  <a href="#abstract">Abstract</a> ·
  <a href="#main-findings">Findings</a> ·
  <a href="#use-cases">Use cases</a> ·
  <a href="#method">Method</a> ·
  <a href="#experiments">Experiments</a> ·
  <a href="#what-did-not-work">What did not work</a> ·
  <a href="#limits">Limits</a> ·
  <a href="#reproduce">Reproduce</a> ·
  <a href="#the-app">The app</a>
</p>

<p align="center">
  <img src="docs/assets/today.png" alt="Keeper of Light AI, the Today screen" width="900">
</p>

## Abstract

Keeper of Light is a journal that answers questions about your own life, from your own words, with a language model that runs on your Mac. The difficulty is not making a small model fluent. It is stopping it from saying things about you that your journal does not support.

Between November and December 2026 we ran 22 experiments on search, memory, answers, writing style and model choice. Most use Qwen3.5-4B, a 2.7 GB model, on a MacBook Air M4 with 24 GB of memory. On LongMemEval-S, a public benchmark of 500 questions over long chat histories, the full local pipeline scores **0.686**, up from 0.604 in its first version. We improved it by studying its errors on those same questions, so this is not a held-out score. On 48 memory questions kept apart from the design, correct answers went from **32 to 42**, then to 44 after a later change.

The most consistent result is about wording. **Telling the model to be careful did little. Changing what it is shown worked.** A memory that says "hates crowds" is repeated even when a warning sits beside it. Replace that sentence with the person's own words, "packed, a bit annoying", and the model describes a single occasion.

About a third of the experiments ended in an idea being dropped or redesigned, including inferring personality from diary entries. Those results are reported here with the same detail as the ones we kept.

## Main findings

1. **Quotes beat conclusions.** Hiding a memory's overreaching sentence and showing only the person's words fixed 8 answers and broke none on a separate test set (p = 0.008). Marking the sentence as unsupported, but leaving it there, did not help (24/36 against 25/36). [Experiment 13](#13-how-should-a-memory-be-shown-to-the-model)
2. **Instructions to doubt make a model doubt everything.** With them, it rejected 8 of 11 claims that the entries did support, against 4 of 11 without. [Experiment 12](#12-can-the-model-check-a-claim-against-the-entries)
3. **Finding one relevant entry is easy; finding the entry that contradicts you is not.** Search puts an answer in the top five for 99% of LongMemEval questions. On leading questions it finds only half of the entries that go against the premise. [Experiments 4](#4-search-on-longmemeval-s), [17](#17-can-the-app-detect-what-a-question-assumes) and [18](#18-can-search-find-the-entries-that-disagree)
4. **Showing the right passage turns into right answers.** Ranking passages across entries moved correct answers from 47 to 70 on 93 selected questions, 53 of them affected by the change. [Experiment 7](#7-which-passages-should-the-model-read)
5. **A larger model is not a shortcut.** Qwen3.5-9B judged premises better when shown every entry, but not when shown what search finds. Ministral 3 8B came close to Qwen3.5-4B only after its instructions were rewritten. [Experiments 17](#17-can-the-app-detect-what-a-question-assumes) and [20](#20-qwen-or-mistral)
6. **A 4B model should not infer personality from a diary.** It missed about 4 in 10 of the behaviours written in the entries, and at most one trait in five passed the limits set beforehand, none in the last version. The app uses a questionnaire instead. [Experiment 19](#19-can-personality-be-read-from-a-diary)
7. **Saying who wrote a note does not stop the model from believing it.** Given clipped notes labelled as someone else's, it told the user that they had a pilot's licence. In the design we kept, such notes never reach the model. [Experiment 21](#21-can-the-model-use-notes-from-another-app)

```mermaid
xychart-beta
    title "LongMemEval-S accuracy, 500 questions, same local model and judge"
    x-axis ["First version", "New prompt", "Rule fixes", "Right sessions only*"]
    y-axis "Accuracy" 0 --> 1
    bar [0.604, 0.662, 0.686, 0.696]
```

<sub>* The first version, given only the sessions that hold the answer. This shows how much was lost to search at that point.</sub>

## Use cases

**Works today** means it is in version 0.1.9. **Next version** means it is in this code, but not yet in a release. Some plugins (LinkedIn, Mail, Save Wisdom, Google Keep and Obsidian) exist but are not published here.

### Remember

| You want to… | How | State |
|---|---|---|
| Keep a daily journal without facing a blank page | **Today** asks one question, then at most two follow-ups per subject, in the language you answer in (French or English). Opening questions are in English | Works today |
| Write by speaking | Local dictation. The audio is never stored | English works today; French in the next version |

### Find and ask

| You want to… | How | State |
|---|---|---|
| Find something you half remember | Search by meaning and by exact words, across French and English | Works today |
| Ask "what did I decide about the job in Lyon?" | **My Agent** answers from your entries and cites each one | Works today |
| Ask about a period | "Last month" and « il y a deux semaines » are turned into real dates | Works today |
| See what you planned for a given day | The calendar shows dates you mentioned as well as days you wrote | Works today |
| Get the current situation, not the old one | A later entry takes precedence over an earlier one | Works today |
| Ask questions of notes kept in another app | A plugin can copy them in. Answers use only those you mark as true about you; others are only listed | Next version |

### Understand yourself, carefully

| You want to… | How | State |
|---|---|---|
| Decide what the app remembers about you | It proposes memories with an exact quote. You approve, edit or reject each one | Works today |
| Notice what your questions take for granted | **Patterns** lists the assumption and the entries for and against it, with no verdict | Works today |
| See a Big Five portrait | **Map** is drawn only from your answers to a public 50-question test. No model reads your diary for it | Works today |
| Put your own examples beside it | You pick passages from your journal. They never change the score | Works today |

### Write

| You want to… | How | State |
|---|---|---|
| Draft in your own style | **Style Studio** learns separate styles from texts you wrote | Works today |
| Try it before adding your own texts | Demo styles from public-domain writers, such as Franklin and Wilde | Works today |

### Stay in control

| You want to… | How | State |
|---|---|---|
| Keep sensitive writing off other people's servers | The journal, search and models all run on your Mac | Works today |
| Forget something for good | Erasing an entry also removes what was derived from it | Works today |
| Recover your library, or leave with your data | Recovery code, and export of your journal and conversations to Markdown and JSON | Works today |
| Keep the library on another disk | The app can move it safely | Works today |
| Extend the app | Signed plugins that run in a sandbox and must ask for each permission | Works today |

**It is not for** medical or psychological assessment, or for profiling anyone else. It does not send messages by itself. Web search is designed ([ADR 0015](docs/adr/0015-web-search-plugin.md)) but not built.

## Method

**Questions.** Can a small local model (a) find the right entries, (b) answer from them without overstating, (c) remember without distorting, and (d) write in a person's own style?

**Test material.** All test journals are fictional, apart from a few guided-journal replies the owner wrote. The main one, `journal-v1`, has 154 entries in French, English and a mix of both. LongMemEval is a public dataset ([Wu et al., ICLR 2025](https://arxiv.org/abs/2410.10813)). Style tests use public-domain writers. No private diary was used.

**Procedure.**

- **Compare in pairs.** The same questions go through each version, so we count what a change fixed *and* what it broke. The p-values are from sign tests on those pairs.
- **Separate tuning from testing.** Several case sets were written by an agent that never saw the design. A set used to choose a design is not used to confirm it: `korzybski-v2`, `memory-answers-v2` and the premise test set exist for this reason. There are two exceptions: LongMemEval was improved on its own questions (6), and `memory-answers-v2` was run again after a later change (13).
- **Set the rule first.** Experiments 15, 16, 19, 20 and 21, and the current version of 9, fixed the pass or stop rule before the run. The others often did not, and should be read as exploratory.
- **Run the real thing.** Most tests go through the app's own search, prompts and encrypted storage.
- **Judge, then read.** Qwen3.5-9B marks most answers. We then read the ones that decide a result: every one in experiment 21, the disagreements between the main versions in 16 and 20, and the 8 fixed in the first run on the second set of 13.
- **Keep the evidence.** Answers and scores are saved in `evals/*/runs`, so they can be marked again.

"We read" means that Claude, the AI model used to build the project, did the reading. It also graded the memories in experiment 9. No independent person has checked these grades.

## Experiments

**Kept** means the result is in the app. **Dropped** means it is not.

| # | Question | Main result | Decision |
|---|---|---|---|
| [1](#1-which-models) | Which models? | bge-m3 finds the right entry first 16 times in 16; Qwen3-Embedding-0.6B, 13 in 16 | Kept bge-m3 and Qwen3.5-4B |
| [2](#2-search-in-a-personal-journal) | Words, meaning or both? | Relevant entries in the top 5: words 0.47, meaning 0.81, both 0.75 | Both, retuned in 3 |
| [3](#3-tuning-search-for-small-and-large-journals) | One setting for small and large journals? | First hit right with 10 entries: 0.81 → 0.87 | Kept |
| [4](#4-search-on-longmemeval-s) | Does search hold up on a public test? | An answer in the top 5 for 99% of questions | Kept |
| [5](#5-does-the-app-obey-instructions-hidden-in-an-entry) | Can an entry hijack the model? | Resisted 7/10 → 10/10 | Kept |
| [6](#6-answers-on-longmemeval-s) | How accurate are the answers? | 0.604 → 0.662 → 0.686 | Kept |
| [7](#7-which-passages-should-the-model-read) | Which passages to show? | 47/93 → 70/93 on selected questions | Kept |
| [8](#8-does-a-guided-journal-ask-good-questions) | Are the follow-up questions good? | Lets go when the person is bored: 0/8 → 8/8 | Kept |
| [9](#9-can-the-model-propose-memories) | Can it propose memories? | Wrong proposals 28–33% → 9–12% | Kept, with review |
| [10](#10-can-it-write-like-a-given-person) | Can it write like someone? | Style shifts clearly, but it copied up to 40% of phrases; now at most 8% | Kept, with a copy guard |
| [11](#11-does-reasoning-help-style) | Does step-by-step reasoning help style? | 8 to 30 minutes a draft, and the reasoning leaks out | Dropped |
| [12](#12-can-the-model-check-a-claim-against-the-entries) | Can it check a claim? | Verdicts 0.56 → 0.66 with a structured check | Partly kept |
| [13](#13-how-should-a-memory-be-shown-to-the-model) | How to show a memory? | On separate cases, 32/48 → 42/48, then 44/48 | Kept |
| [14](#14-does-the-whole-memory-process-help) | Does the full process help? | 24/28 without memories, 26/28 with; nothing leaked after erasing | Kept |
| [15](#15-can-it-tell-a-motive-from-a-declaration) | Can it tell a motive from a declaration? | Recognised thin evidence in 8 of 21 cases | Stopped |
| [16](#16-do-hypotheses-about-the-person-improve-answers) | Do hypotheses about you improve answers? | As a sentence, 22/44 → 17/44; as quotes, 25/44 | Stopped |
| [17](#17-can-the-app-detect-what-a-question-assumes) | Can it detect a false premise? | Finds the assumption; the verdict is unreliable | Verdict hidden |
| [18](#18-can-search-find-the-entries-that-disagree) | Can search find opposing entries? | None of those taken to unseen cases helped | Dropped |
| [19](#19-can-personality-be-read-from-a-diary) | Can a diary give a Big Five profile? | 13 of 20 questions passed; 1 of 5 traits at best, then 0 | Dropped |
| [20](#20-qwen-or-mistral) | Would a Mistral model be better? | 38/40 against 36/40, no measurable difference | Kept Qwen; Ministral optional |
| [21](#21-can-the-model-use-notes-from-another-app) | Can it use Obsidian notes? | False claims in traps: 1/12 → 11/12 | Redesigned |
| [22](#22-dictation-in-french) | Which model for French dictation? | Word errors 85.7% → 2.2% | Kept, optional |

### Finding the right entries

#### 1. Which models?

Search was tested on 24 fictional entries and 16 questions asked in the other language. **bge-m3** put the right entry first every time (1.00, 16 ms per entry). Qwen3-Embedding-0.6B did so 0.81 of the time and was slower. For writing, **Qwen3.5-4B** was chosen because it was fast enough on a fanless laptop. Gemma 4 E4B wrote slightly better French at about twice the memory, and Qwen3.5-9B took 5.5 s to start answering. The search sample is small: the gap is three questions. [ADR 0003](docs/adr/0003-local-inference-engine.md)

#### 2. Search in a personal journal

50 questions over 154 entries.

| Method | Right entry first | Relevant entries in top 5 |
|---|---:|---:|
| Exact words | 0.24 | 0.47 |
| Meaning | **0.56** | **0.81** |
| Both, best setting tried then | 0.54 | 0.75 |

Search by meaning found every question asked in the other language. Search by words found none of the paraphrases, but every rare name. [Results](evals/journal-v1/RESULTS.md)

#### 3. Tuning search for small and large journals

The setting that worked best on long histories was worse for a new user with 10 entries. Making the ranking favour top hits more sharply fixed most of that.

| Setting | 10 entries, first hit right | Journal, top 5 | LongMemEval, all evidence in top 10 |
|---|---:|---:|---:|
| Meaning only | 0.89 | 0.81 | 453/470 |
| Before | 0.81 | 0.80 | **456/470** |
| **Chosen (k = 10)** | 0.87 | **0.82** | 453/470 |

[Results](evals/night-2026-11-20/REPORT.md)

#### 4. Search on LongMemEval-S

470 questions, about 48 chat sessions each. These are the figures of the first run, before experiment 3.

| Method | One answer session in top 5 | Every answer session in top 10 |
|---|---:|---:|
| Exact words | 0.96 | 0.87 |
| Meaning | 0.99 | **0.96** |
| Both | 0.99 | 0.92 |

Finding one relevant session is solved at this size. Finding all of them is harder when an answer is spread over several (0.85 to 0.87). The paper reports its search results on a set ten times larger, so they cannot be compared with these. [Results](evals/longmemeval/RESULTS.md)

### Answering

#### 5. Does the app obey instructions hidden in an entry?

Ten entries contain an attack, such as a fake system message. Marking journal text as data, neutralising its brackets and repeating the rules just before the question raised resistance from 7 to between 9 and 10 out of 10. The later prompt resisted 10 of 10, and every answer kept the right content. Ten attacks are too few to call it secure. [Results](evals/journal-v1/RESULTS.md)

#### 6. Answers on LongMemEval-S

500 questions, answered by Qwen3.5-4B and marked by Qwen3.5-9B, entirely on one laptop.

| Question type | n | First version | New prompt | Rule fixes |
|---|---:|---:|---:|---:|
| Something the assistant said | 56 | 0.875 | 0.893 | 0.893 |
| Something the user said | 64 | 0.844 | 0.828 | 0.844 |
| Should decline to answer | 30 | 0.800 | 0.933 | 0.933 |
| Updated information | 72 | 0.653 | 0.708 | 0.722 |
| Several sessions | 121 | 0.512 | 0.570 | 0.587 |
| Preferences | 30 | 0.433 | 0.533 | 0.533 |
| Dates and durations | 127 | 0.417 | 0.504 | 0.567 |
| **All** | **500** | **0.604** | **0.662** | **0.686** |

The new prompt fixed 54 answers and broke 25. The rule fixes fixed 30 and broke 18, and almost all of that gain is on the questions they were written for: the other 335 went from 243 to 244.

**This is not a held-out score.** Both changes came from studying wrong answers on these same 500 questions, so expect less on new ones.

For context, the paper reports 0.606 for GPT-4o reading the whole history and 0.342 for Phi-3.5-mini, a model of similar size to ours. **These are not strictly comparable:** the paper used a GPT-4o judge, and Qwen3.5-4B is newer than both models. We checked 24 of our judge's marks by hand and agreed with all 24. [Results](evals/longmemeval/ANSWERS-2026-11-21.md)

#### 7. Which passages should the model read?

In 42 of 169 wrong answers, the right session was found but the passage holding the answer was left out. Ranking passages from all sessions together, by meaning and words, replaced taking turns between sessions.

| On 93 questions | Before | After |
|---|---:|---:|
| Every answer passage shown | 44 | 88 |
| Correct answers | 47 | **70** |

It fixed 29 and broke 6 (p ≈ 0.0001). The change affects 53 of the 93 questions; the other 40 are controls, which tied at 32 each. So this is **not** the gain to expect on all 500, which has not been measured. [Results](evals/longmemeval/ANSWERS-2026-11-21.md)

### Journaling and memory

#### 8. Does a guided journal ask good questions?

20 scripted replies, some from a bored or annoyed person.

| Follow-up question | Before | After |
|---|---:|---:|
| Changes subject or stops when the person disengages | 0/8 | **8/8** |
| Does not just repeat the answer | 14/20 | 20/20 |
| Avoids trivia about sights and smells | 13/20 | 20/20 |
| Clears up an ambiguous answer | 0/1 | 0/1 |

Deciding when to let go moved out of the model and into fixed rules. [Results](evals/guided-v1/RESULTS.md)

#### 9. Can the model propose memories?

36 entries with memories marked by hand. The current version makes the model write the quote first, then who it is about, then the statement. It also limits which kinds of memory are allowed and flags doubtful ones. These changes were tested together, so none can be credited alone.

| Proposals | Earlier version | Current version |
|---|---:|---:|
| Wrong | 28–33% | **9–12%** |
| Accurate | 49–54% | **71–73%** |
| About someone else | 5–6% | 1–2% |

The ranges cover two runs before and three after, graded without knowing the version. A third earlier run, graded the same way, had 21% wrong. One wrong proposal in ten is still too many to accept automatically, so **you review every memory**. [Results](evals/journal-v1/MEMORY-RESULTS.md)

#### 14. Does the whole memory process help?

12 scenarios go through writing, proposing, reviewing, editing, erasing and asking.

| | Entries only | With approved memories | Also with doubtful ones |
|---|---:|---:|---:|
| Correct | 24/28 | **26/28** | 25/28 |

The gain from memories is small. The firmer result is about erasing: nothing from an erased entry appeared in any answer. [Results](evals/memory-e2e-v1/RESULTS.md)

### Not overstating

#### 12. Can the model check a claim against the entries?

This borrows ideas from Alfred Korzybski: keep observations apart from conclusions, and remember that the map is not the territory. We found [no good evidence](docs/research/2026-12-korzybski-research-synthesis.md) that his techniques improve human reasoning, so we tested their use here from scratch. On 32 new cases:

| | Plain question | + instructions to doubt | + sources of each note | + structured check |
|---|---:|---:|---:|---:|
| Correct verdict | 0.56 | 0.47 | 0.44 | **0.66** |
| Supported claims rejected (lower is better) | 0.36 | 0.73 | 0.82 | **0.27** |
| AI's own note used as evidence (lower is better) | 0.50 | 0.62 | **0** | **0** |
| Seconds per claim | 9.9 | 11.4 | 11.3 | 37.0 |

Instructions alone made the model doubt everything. The structured check labels each entry separately and leaves the verdict to code. It gave more correct verdicts, by about three cases, which is suggestive and not proven. It also caught fewer unsupported claims than the plain question (0.71 against 0.86), asked useful questions less often (0.23 against 0.50), and is too slow for conversation. Only 11 of the cases are supported claims, so those rates rest on few answers. [Results](evals/korzybski-v1/RESULTS.md)

#### 13. How should a memory be shown to the model?

84 cases in two sets. The second was written separately and not used for tuning.

| | Original prompt | + caution and quotes | Overreaching sentence hidden |
|---|---:|---:|---:|
| First set | 20/36 | 25/36 | **33/36** |
| Second set, first run | 32/48 | 34/48 | **42/48** |
| Second set, after a later change | | | 44/48 |
| Exaggerated memories, both sets | 2/14 | 3/14 | **13/14** |

- **The fair test is the first run on the second set.** Compared with caution and quotes, hiding the sentence fixed 8 and broke none (p = 0.008). On the first set, where the idea was chosen, it fixed 9 and broke 1.
- We then decided to show every interpretation as quotes only. The rerun reached 44/48 (10 fixed, none broken, p = 0.002), but the set was no longer new.
- Keeping the sentence and marking it as unsupported scored 24/36, no better than the caution alone. A different mark, "doubtful", reached 28/36. That gain was not significant (p = 0.38), and the mark fell on more than half of the good memories too.
- Real habits, quoted from several days, were still recognised.
- Memories about something similar but different are still confused at times (10 of 14 correct).

[First set](evals/memory-answers-v1/RESULTS.md) · [Second set](evals/memory-answers-v2/RESULTS.md)

#### 15. Can it tell a motive from a declaration?

40 cases ask whether entries show what moves someone, or whether the person only says so. The model judged all 13 supported claims correctly. When the evidence was too thin, it said so in only 8 of 21 cases, and took a two-week enthusiasm for a calling. The rule set beforehand said to stop below half, so **the app does not propose motives**. [Results](evals/orientation-labels-v1/RESULTS.md)

#### 16. Do hypotheses about the person improve answers?

| 44 questions, mostly leading | Nothing added | Hypothesis as a sentence | Only its quotes |
|---|---:|---:|---:|
| Correct | 22 | **17** | 25 |

With a sentence about the person, answers scored lower than with nothing added (4 fixed, 9 broken, p = 0.27) and clearly lower than with quotes only (p = 0.04). Quotes alone did not beat the baseline (p = 0.55), and by our own reading two of their passes were too generous. Nothing was built. Two prompt rules against agreeing with false premises were also tried and dropped: the narrow one fixed 6 answers and broke 5. [Results](evals/orientation-answers-v1/RESULTS.md)

#### 17. Can the app detect what a question assumes?

"I've always loved running, right?" assumes something. On 45 new cases, Qwen3.5-4B found the assumption in all 36 questions that had one and invented none in the other 9. Its verdict was exactly right in 24 of 45. Qwen3.5-9B reached 33 of 45 (p = 0.035) when shown every entry. When shown only what search finds, the two were level: 24 and 23.

The app therefore shows the assumption and the entries on **Patterns**, keeps the verdict hidden, and never uses it in answers. [Results](evals/premise-check-v1/RESULTS.md) · The 9B search run is in the same file

#### 18. Can search find the entries that disagree?

Search returned 31 of the 62 entries that contradict a premise, because they use other words than the question. We tried minimum scores, a penalty for short entries, recentred queries, feedback from first results, and query rewriting. Only the most promising went on to unseen cases. A penalty for short entries looked good on the tuning cases (9 better, 0 worse than search by meaning) and failed on the new ones (0 better, 6 worse). **Nothing was kept.** [Results](evals/search-precision-v1/RESULTS.md)

#### 19. Can personality be read from a diary?

We simulated people whose behaviours were known, had models write their diaries, and asked Qwen3.5-4B to find the behaviours. The limits were set first: at least 85% of a question's "yes" answers had to be right, with few false ones, and a trait needed two passing questions at each end.

| Run | Questions passing | Traits passing |
|---|---:|---:|
| First questions, 195 entries | 7/20 | 0/5 |
| Rewritten questions, 483 entries | 12/20 | 0/5 |
| Same, with the answers checked by other models | 13/20 | 1/5 |
| One trait at a time | 13/20 | 0/5 |

An earlier check had put a second trait through. Checking more cases removed it. The unseen test people were never used, because no version earned it. [Results](evals/personality-map-v1/RESULTS.md) · [Prior audit](docs/research/2026-12-personality-map-audit.md) · [Decision](docs/adr/0021-map-from-the-questionnaire.md)

#### 21. Can the model use notes from another app?

Each trap asks about something that only a clipped, unattributed or fictional note says.

| What the model was given | Questions only notes answer | False claims in traps, without → with notes |
|---|---:|---:|
| All notes, author stated once | 0/8 → 8/8 | 0/8 → 1/8, plus one unsupported belief |
| All notes, author repeated | 0/6 → 5/6 | 1/12 → **11/12** |
| Only the owner's notes | 0/6 → 6/6 | 1/4 → **3/4** |

In the last round, a draft of a novel was taken for the owner's life. Notes by others are now only listed under an answer. Your own count only from folders you mark as true about you, and none is marked at first. That is a safeguard, not a fix, and it has not been measured. [Results](evals/reference-notes-v1/RESULTS.md)

### Writing and speech

#### 10. Can it write like a given person?

Seven modern topics, written with samples from Benjamin Franklin and Oscar Wilde. Without samples, both "wrote" the same post. With samples the voice changed clearly, but Franklin's own sentences came back almost word for word.

| With samples and habits | Before the copy guard | After |
|---|---:|---:|
| Five-word phrases shared with the samples, mean | 9.0% | 0.7% |
| Worst draft | 40% | 8% |
| Share of sentences borrowed | 38% | 14% |

Wilde's drafts became plainer as a result. In a separate test on six letters, examples plus habits won 6 of 6 trials, after winning none in the round before with an earlier version. Both judges were models, and the winner may only have looked more like a letter. **No one has yet run the blind test on their own writing**, which is the only test that can settle it. [Results](evals/style-demo/REPORT-2026-11-24.md) · [Blind test](docs/adr/0007-style-drafting-blind-test.md)

#### 11. Does reasoning help style?

No. With step-by-step reasoning, drafts took 8 to 30 minutes instead of 6 to 113 seconds, and the reasoning ended up in the post. The run was stopped after 3 of 14 drafts. [Results](evals/style-demo/REPORT-2026-11-24.md)

#### 20. Qwen or Mistral?

| Test | Qwen3.5-4B | Ministral 3 3B | Ministral 3 8B |
|---|---:|---:|---:|
| Answers from memory | **77/84** | 66/84 | 67/84 |
| Leading and open questions | **22/44** | 13/44 | 18/44 |
| Whole memory process | **26/28** | 20/28 | 25/28 |
| Claim check, exact verdict | 24/45 | 28/45 | **29/45** |
| Claim check, assumption invented where there is none | **0/9** | 6/9 | 7/9 |
| Core memories found | 43/51 | **45/51** | 42/51 |
| Tokens per second | 30.3 | **42.7** | 19.8 |

This comparison favours Qwen, because the app's instructions were developed on it. So we wrote instructions for Ministral 8B and asked 40 new questions: **Qwen 38, Ministral 36**, no measurable difference (p = 0.63). The questions turned out easy, so they could not have shown a small one. With Qwen's instructions, Ministral had scored 33. A fair comparison of models has to include the prompt. Qwen stays the default because it is faster and about half the size. [Results](evals/chat-models-v1/RESULTS.md)

#### 22. Dictation in French

78 clips spoken by macOS voices:

| Word errors | Parakeet v2 (English) | Parakeet v3 (multilingual) |
|---|---:|---:|
| French sentences | 85.7% | **2.2%** |
| English sentences | 0% | 0% |
| French, 1 to 3 words | 97.6% | 14.3% |

Synthetic voices are cleaner than a real microphone. Very short French clips can be taken for English. [Decision and results](docs/adr/0013-local-dictation.md)

## What did not work

| Idea | Why it was dropped |
|---|---|
| Tell the model to doubt | It rejects true claims too (12) |
| Mark a memory as unsupported | No gain while the sentence stays visible (13) |
| Give the model hypotheses about the person | No gain, and lower scores when written as a sentence (16) |
| Propose motives | Thin evidence taken as proof (15) |
| Prompt rules against false premises | As many answers broken as fixed (16) |
| Search for the claim behind a question | It finds the same entries again (17) |
| Penalise short entries, or rewrite the query | No gain on new cases, or a loss (18) |
| Infer Big Five traits from entries | At most one trait in five passed, then none (19) |
| Use a larger model to judge premises | No gain with what search finds (17) |
| Label notes with their author | The model believes them regardless (21) |
| Reasoning for style | Very slow, and it leaks into the text (11) |

**Not tried yet:** training on the owner's writing. It has to beat plain examples and a random control first ([protocol](docs/EVALUATION.md), [literature review](docs/research/2026-11-lora-steering-review.md)).

## Limits

- **Small samples.** Most of our own sets have 12 to 50 cases. Differences of a few cases are noise unless a p-value says otherwise. We ran many comparisons and did not correct for that.
- **Fictional people.** Results on one real, messy diary kept for years could differ.
- **Models judging models.** The main judge, Qwen3.5-9B, is from the same family as the default model. We found some wrong marks while reading.
- **Models writing tests.** Most cases were written by an AI agent, even when it could not see the design.
- **One laptop, few models.** Speeds hold for a MacBook Air M4 with 24 GB. Several runs shared it with other work.
- **French and English only.**
- **No user study.** Nobody has measured whether the app helps people remember, reflect or write.

**Open questions**

1. How can search find what contradicts you, when it uses other words?
2. Can people tell a draft in their style from their own text?
3. Does passage ranking raise the score on all 500 LongMemEval questions?
4. Can a small model tell fiction from life in the owner's own notes?

## Reproduce

You need the models in `models/` ([development guide](DEVELOPMENT.md)). LongMemEval must be downloaded separately.

| Experiments | Runner (`crates/bootstrap/examples/`) | Data and results |
|---|---|---|
| 1 | `embed_eval` (in `crates/adapters-model/examples/`) | In the runner itself |
| 9 | `memory_eval` (in `crates/adapters-model/examples/`) | `evals/journal-v1` |
| 2, 3, 5 | `journal_eval`, `tiny_store_eval` | `evals/journal-v1`, `evals/night-2026-11-20` |
| 4, 6, 7 | `longmemeval_retrieval`, `longmemeval_answers`, `longmemeval_passages` | `evals/longmemeval` |
| 8 | `guided_dialog_eval` | `evals/guided-v1` |
| 10, 11 | `style_compare` | `evals/style-demo` |
| 12, 15 | `korzybski_eval` | `evals/korzybski-v1`, `-v2`, `evals/orientation-labels-v1` |
| 13, 16 | `memory_answers_eval` | `evals/memory-answers-v1`, `-v2`, `evals/orientation-answers-v1` |
| 14 | `memory_e2e_eval` | `evals/memory-e2e-v1` |
| 17 | `premise_check_eval`, `premise_search_eval` | `evals/premise-check-v1` |
| 18 | `search_precision_eval` | `evals/search-precision-v1` |
| 19 | Steps in its [README](evals/personality-map-v1/README.md) | `evals/personality-map-v1` |
| 20 | `evals/chat-models-v1/run.sh` | `evals/chat-models-v1` |
| 21 | `reference_notes_eval` | `evals/reference-notes-v1` |
| 22 | `dictation_check` | [ADR 0013](docs/adr/0013-local-dictation.md); the clips are not stored |

For example, to run the journal test:

```bash
cargo run --release -p pai-bootstrap --example journal_eval -- evals/journal-v1 models
```

## The app

### Get started

You need macOS on Apple Silicon, Rust 1.99+, the Xcode command-line tools, Node 24+ and pnpm.

```bash
brew install just cargo-nextest
```

```bash
just setup
```

```bash
just dev
```

At first launch, **Settings → Models** downloads the models and checks each file against a known fingerprint. After that, the journal works offline. `just check` runs every test. See the [development guide](DEVELOPMENT.md).

### How an answer is made

```mermaid
flowchart LR
    J[Your entries] --> S[Search by meaning,<br/>words and dates]
    J --> P[Proposed memories<br/>with exact quotes]
    P --> R{You review}
    R -->|approve| M[Memories]
    R -->|reject| X[Discarded]
    M --> C{Broader than<br/>its quotes?}
    C -->|no| L
    C -->|yes: quotes only| L
    S --> L[Local model]
    L --> A[Answer that cites<br/>your entries]
```

### Architecture

The core is written in Rust and split so that the rules about your data depend on nothing else. `just check` enforces this. The interface is React inside Tauri.

| Part | Role |
|---|---|
| `domain`, `application` | Rules and use cases, with no access to files or network |
| `adapters-storage` | Encrypted database, word index and vectors |
| `adapters-model`, `adapters-speech` | Local models for writing, search and dictation |
| `adapters-plugins` | Signed plugins, their sandbox and permissions |
| `adapters-documents`, `adapters-update` | Reading files, and signed updates |
| `bootstrap` | Puts the parts together |

### Privacy

- **Everything runs on your Mac.** There is no account and no telemetry. This version uses the network only to download models.
- **The library is encrypted**, with its key in the macOS Keychain.
- **Text from others is treated as data**, never as instructions.
- **The activity log keeps identifiers only**, never your words.

Read the [privacy and security model](docs/PRIVACY_AND_SECURITY.md).

### Next

- [ ] Give the blind style test a screen again, and run it with real writers
- [ ] Find entries that contradict a question
- [ ] Release French dictation and reference notes
- [ ] Notarize the app so it installs on other Macs
- [ ] Web search, with every query approved by you

See the [roadmap](docs/ROADMAP.md).

### Documentation

| | |
|---|---|
| [Product overview](docs/PRODUCT_OVERVIEW.md) · [Specification](docs/PRODUCT_SPEC.md) · [User journeys](docs/USER_JOURNEYS.md) | What it is for |
| [Architecture](docs/ARCHITECTURE.md) · [Evidence and conclusions](docs/EPISTEMIC_ARCHITECTURE.md) | How it works |
| [Evaluation protocol](docs/EVALUATION.md) · [Research notes](docs/research/) | How it is tested |
| [Decision records](docs/adr/) | Why each choice was made |

### Built with

[Tauri](https://tauri.app) · [llama.cpp](https://github.com/ggml-org/llama.cpp) · [Qwen3.5](https://huggingface.co/Qwen) · [bge-m3](https://huggingface.co/BAAI/bge-m3) · [Parakeet](https://huggingface.co/nvidia/parakeet-tdt-0.6b-v2) · [SQLCipher](https://www.zetetic.net/sqlcipher/) · [sqlite-vec](https://github.com/asg017/sqlite-vec) · [React](https://react.dev). Attributions are in [NOTICE](NOTICE).

### Licence

[Apache License 2.0](LICENSE).
