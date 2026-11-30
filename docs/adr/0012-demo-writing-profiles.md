# ADR 0012 — Demo Writing Profiles

- **Status:** Accepted (first implementation 2026-11-24)
- **Date:** 2026-11-24
- **Decision owners:** Product and engineering
- **Related:** [ADR 0006](0006-style-studio.md) (samples, profiles, eligibility), [ADR 0007](0007-style-drafting-blind-test.md) (blind test), migration 0015 (LinkedIn sample origins), [Privacy rules 3, 5](../PRIVACY_AND_SECURITY.md), [`NOTICE`](../../NOTICE)

## Context

A new owner opens Style Studio with an empty "Me" profile. Every style card says "No samples yet", and the **Use** button only appears at five samples. They cannot see what a style does until they have imported their own writing.

We want a few **demo people**: ready-made writing profiles that anyone can use to try the four styles (Texting, LinkedIn, Essay, X). The same data can later serve demos and tests of other features.

Constraints:

- **No network calls.** The samples must ship inside the app, bundled at build time.
- **Licences.** Only text whose licence is clear: public domain first, then CC0 or CC BY. Credit every source, even when the law does not require it.
- **No impersonation.** Prefer historical, public-domain authors. A living author could only appear as "inspired by the public writing of …", with attribution.
- **Owner data stays the owner's.** Third-party text never silently becomes owner style data (architecture invariant 3, privacy rule 5). Demo text must never enter the journal, memory, answers or the owner's own profiles.

## Decision

### 1. A demo person is a read-only writing profile

- **Profile.** `writing_profiles.demo_key` (migration 0016) holds the person's stable key from the seed (`franklin`). It is `NULL` for the owner's profiles. A partial unique index allows one profile per demo person. The profile is named after the person; if the owner already uses that name, it becomes "Name (demo)", and if that is taken too the person is skipped and reported.
- **Samples.** Each demo sample is a normal sample (ADR 0006 §1: a source plus one segment) with:
  - origin **`demo`**, whose path is the public page it was taken from (migration 0016 widens the origin CHECK; a demo origin needs a path);
  - authorship **`third_party`**, which is true: the owner did not write it;
  - scope **Public** (`public_content_approved`): the text is already public, so drafts for any destination may use it as an example;
  - the context label of the style it illustrates.
- **Eligibility.** A sample is style-eligible if the owner wrote it **or** its origin is `demo` (`WritingSample::is_style_eligible`, and the same rule inside the SQL query, ADR 0004: filter inside the query). Because a demo profile accepts no other sample, and demo samples are only ever stored in their demo profile, a demo sample can only teach its own person's style. The owner's profiles still count only text the owner wrote.
- **Read-only.** The use cases refuse, with `DemoReadOnly`:
  - importing into a demo profile (paste, files);
  - importing with a `demo` origin through IPC (only the seeder creates it; IPC can only send `pasted` or `file` anyway);
  - changing a demo sample's authorship or label, deleting it on its own, or making it a blind-test sample (the blind test asks "which one is you?", which a demo cannot answer).

### 2. Bundled seed, added and removed by the owner

- **Seed file.** `crates/bootstrap/demo-profiles/people.json` is compiled into the app (`include_str!`). Each person has a key, a name, one line about them, a credit line, a licence, the list of public works used (title and URL) and the samples (label, title, text, source URL). A test checks the seed at build time: unique keys and texts, every source listed, at least five samples per style present (the "thin" threshold), sensible lengths.
- **Opt-in.** Nothing is added on its own. Style Studio shows a hint while the owner has no samples at all ("Try demo people"), and the profile picker has **Demo people…** at any time. The dialog lists each person with their styles, licence and sources, and adds them all.
- **Idempotent add.** Adding again only fills in what is missing (a profile already present keeps its id; samples already there are skipped by content hash). A newer app version can ship more samples the same way.
- **Remove.** **Remove demo people** permanently erases every demo profile and its samples in one transaction, with the same erase as deleting a sample (secure delete, WAL checkpoint). The owner's own profiles and samples are never touched; the use case checks that a demo profile holds only demo samples before erasing.
- **Audit.** `style.demo.add` (profile id and person key) and `style.demo.remove` (a count). No text.

### 3. The people (owner's choice, 2026-11-24)

| Person | Styles | Samples | Source |
| --- | --- | --- | --- |
| **Benjamin Franklin** (1706–1790) | LinkedIn (Advice to a Young Tradesman, Hints to Those That Would Be Rich), X (Poor Richard's sayings from The Way to Wealth), Texting (short letters), Essay (The Whistle, The Ephemera…) | 31 | *Memoirs of Benjamin Franklin*, Vol. II (1860), Gutenberg #40236 |
| **Oscar Wilde** (1854–1900) | X (Phrases and Philosophies for the Use of the Young), Essay (Intentions, The Soul of Man under Socialism) | 17 | Gutenberg #14062, #887, #1017 |

Both are public domain in the US and under life+70; the editions predate 1929 and add no translation. Also considered and set aside for now: Thoreau, Madame de Sévigné (a French voice), Mark Twain (period racism in the letters). Rejected for unclear licence or impersonation risk: modern Montaigne translations, living bloggers (even CC BY).

Excerpts are picked by hand to avoid period misogyny and similar. `scripts/sample-data/demo_profiles.py` rebuilds the seed from the Gutenberg plain texts: every excerpt is copied exactly (italic underscores removed), and the X maxims are checked against the source text.

### 4. Kept out of the owner's data

Demo samples are writing samples, so the existing rules already keep them out of the journal index, memory consolidation and answers (ADR 0006 §1). They are not exported (samples are not exported yet, ADR 0006 open question 5). The agent can write in a demo profile's voice when the owner picks it explicitly (voice picker, marked "demo"); that is the point of the demo.

Observation overrides are stored per context label, not per profile (ADR 0006 §6), so hiding an observation on a demo profile hides it on the owner's profile for that label too. That is existing behaviour for all profiles.

### 5. Attribution

- Each demo profile shows its credit line and licence in Style Studio, and the dialog lists its sources.
- `NOTICE` lists every person, work, URL and licence.
- Public-domain text needs no licence, but we credit it anyway. Project Gutenberg texts are used without the Gutenberg header, licence or name in the samples, which is what Gutenberg asks for when only the public-domain text is redistributed; the source URL is kept as the sample's origin.

## Consequences

- The "only your own writing" rule now has one narrow, visible exception: a demo profile. It is marked everywhere it appears (badge in the picker, note on the page, "demo" in the voice picker, "Demo" on each sample).
- The seed adds tens of kilobytes to the binary.
- Migration 0016 rebuilds `writing_samples` a second time (after 0015), with foreign keys off, like 0015.
- Demo voices are period voices (18th–19th century). They show what each style card does; they are not a model of modern texting or LinkedIn posts.

## Open questions for the owner

1. Add the demo people automatically to a brand-new library, or keep them opt-in (current)?
2. Add a French demo voice (Madame de Sévigné) for the French checks (tu/vous), and Thoreau?
3. Should the blind test allow a demo profile, as a way to try it without own writing?
