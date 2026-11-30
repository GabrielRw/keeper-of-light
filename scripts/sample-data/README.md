# Sample data for local testing

Public-domain writing used to try Style Studio (samples, profiles, example retrieval, the blind test) before the owner's own archive is imported. Never import it into the real library: use a dev build (`just dev`), which opens the separate `library-dev` library.

## Mark Twain's letters

[*The Letters of Mark Twain*](https://www.gutenberg.org/ebooks/3199), edited by Albert Bigelow Paine (Project Gutenberg, volumes 1–6, public domain in the US).

```bash
just twain-letters
```

This writes about 420 letters as Markdown files to `../Personal AI Test Data/twain-letters`, next to the repository (override with `just twain-letters out=/some/folder`). Downloads go to `~/.cache/personal-ai/twain-letters` once, from the official `gutenberg.pglaf.org` mirror (gutenberg.org as a fallback). Nothing is written inside the repository.

What the splitter keeps:

- **Only Twain's own words.** Paine's commentary, his "To X, in Y:" headers and his bracketed notes are dropped. So are letters signed by anyone else (letters *to* Twain) and notes under 60 words.
- **The dateline and signature** of each letter. A postscript is kept only when it starts with "P. S." or "N. B."
- **File names** start with the letter's date when it can be read, then the recipient.

Two folders, one per context:

| Folder | Letters | Import with |
| --- | --- | --- |
| `personal/` | Family and friends (about 400) | Who wrote this: **Me**; context: **Essays** (PRODUCT_SPEC §2.2 lists letters under Essays) |
| `business/` | Publishers, editors, his publishing company (about 20) | **Me**; **Professional** |

The business set is small; it is enough to see a second profile, not to run a blind test.

**Caveats.**

- These are 19th-century letters and contain racist language of the period. Drafts written from them may echo it.
- The split is heuristic. A few letters may be merged or cut, and unlabelled postscripts are lost.
- Twain's letters are almost all in English, so the French checks (tu/vous) are not exercised.

Run `python3 scripts/sample-data/twain_letters.py --self-test` after changing the splitter.
