#!/usr/bin/env python3
"""Split *The Letters of Mark Twain* (Project Gutenberg, public domain) into
Style Studio writing samples, for local testing only.

The six volumes mix Twain's letters with Albert Bigelow Paine's commentary
and with letters *to* Twain. The splitter keeps only Twain's own text:

- Paine's commentary (indented by 5 spaces), his "To X, in Y:" headers and
  his bracketed notes are dropped.
- A letter is kept only if its signature is Twain's (SAM, MARK, S. L. C.,
  S. L. CLEMENS, MARK TWAIN, YOUTH, PAPA, ...). Letters signed by anyone
  else are left out.
- After the signature only a postscript ("P. S.", "N. B.") is kept: Paine's
  commentary sometimes follows a letter without indentation. Unlabelled
  postscripts are lost; precision matters more than recall here.
- Very short notes (under --min-words) are left out.

Output: one Markdown file per letter, in two folders:
  personal/  family and friends   -> import with context "Essays"
  business/  publishers, editors   -> import with context "Professional"
(PRODUCT_SPEC §2.2 lists letters under Essays and work mail under
Professional.) File names start with the letter's date when it can be read.

Usage:
  python3 scripts/sample-data/twain_letters.py --out ~/Desktop/twain-letters
  python3 scripts/sample-data/twain_letters.py --source DIR --out DIR
  python3 scripts/sample-data/twain_letters.py --self-test

Without --source the volumes are downloaded once from a Project Gutenberg
mirror into --cache. Standard library only (Python 3.9+).
"""

import argparse
import re
import sys
import urllib.request
from pathlib import Path

VOLUMES = [3193, 3194, 3195, 3196, 3197, 3198]
MIRRORS = [
    "https://gutenberg.pglaf.org/{a}/{b}/{c}/{id}/{id}-0.txt",
    "https://www.gutenberg.org/cache/epub/{id}/pg{id}.txt",
]

# Signatures Twain used in these volumes (checked against the text).
TWAIN_SIGNATURE = re.compile(
    r"^(SAM|SAML|SAMUEL|MARK|YOUTH|PAPA|CLEMENS|S\.\s*L\.\s*C|SLC|S\.\s*L\.\s*CLEMENS|"
    r"SAML?\.?\s*L\.\s*CLEMENS|SAM\.?\s*L\.\s*CLEMENS|MARK\s+TWAIN|S\.\s*CLEMENS|"
    r"SAMUEL\s+L\.\s*CLEMENS)\b\.?",
    re.IGNORECASE,
)
# Recipients treated as business correspondence.
BUSINESS = re.compile(
    r"Bliss|Webster|Osgood|Harper|Chatto|Routledge|Tauchnitz|Duneka|Alden|Gilder|Fields|"
    r"Editor|editor|Publish|publish|Company|Co\.|Century|Atlantic|Herald|Times|Tribune|"
    r"Gazette|Union|Enterprise|Courant|Bureau|Committee|Secretary|Mr\. .* of ",
)
MONTHS = {
    m: i + 1
    for i, m in enumerate(
        ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"]
    )
}
DATE = re.compile(
    r"\b(Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Sept|Oct|Nov|Dec)[a-z]*\.?\s+(\d{1,2})(?:st|nd|rd|th)?,?\s+'?(\d{2,4})",
    re.IGNORECASE,
)
YEAR = re.compile(r"\b(18[3-9]\d|19[01]\d)\b")
# After the signature, only a postscript still belongs to the letter; any
# other paragraph is Paine's commentary (sometimes not indented).
POSTSCRIPT = re.compile(r"^\s*(P\.\s*P\.\s*S|P\.\s*S|PS\b|N\.\s*B\.)", re.IGNORECASE)


def download(cache: Path) -> list:
    cache.mkdir(parents=True, exist_ok=True)
    paths = []
    for vid in VOLUMES:
        path = cache / f"{vid}.txt"
        if not path.exists() or path.stat().st_size < 10_000:
            s = str(vid)
            for tpl in MIRRORS:
                url = tpl.format(a=s[0], b=s[1], c=s[2], id=vid)
                try:
                    with urllib.request.urlopen(url, timeout=60) as r:
                        data = r.read()
                except OSError:
                    continue
                if b"The Letters Of Mark Twain" in data[:5000] or b"Mark Twain" in data[:5000]:
                    path.write_bytes(data)
                    break
            else:
                sys.exit(f"could not download volume {vid}; pass --source with the .txt files")
        paths.append(path)
    return paths


def body_of(raw: str) -> str:
    text = raw.replace("\r", "")
    start = re.search(r"^\*\*\* ?START OF.*$", text, re.MULTILINE)
    end = re.search(r"^\*\*\* ?END OF.*$", text, re.MULTILINE)
    return text[start.end() if start else 0 : end.start() if end else len(text)]


def blocks(text: str) -> list:
    return [b for b in re.split(r"\n\s*\n", text) if b.strip()]


def indent(line: str) -> int:
    return len(line) - len(line.lstrip(" "))


def kind(block: str) -> str:
    lines = [l for l in block.split("\n") if l.strip()]
    first = lines[0]
    stripped = block.strip()
    if re.fullmatch(r"[\s*]+", stripped):
        return "separator"
    if indent(first) == 0 and stripped.startswith("To ") and stripped.endswith(":") and len(stripped) < 300:
        return "recipient"
    if all(4 <= indent(l) <= 8 for l in lines):
        return "commentary"
    if all(indent(l) >= 12 for l in lines):
        return "indented"  # dateline or signature
    return "body"


class Letter:
    def __init__(self, recipient: str, volume: int):
        self.recipient = recipient
        self.volume = volume
        self.dateline = ""
        self.parts = []  # (kind, text)

    def add(self, k: str, block: str):
        if k == "indented" and not self.parts and not self.dateline:
            self.dateline = " ".join(block.split())
            return
        self.parts.append((k, block))

    def has_body(self) -> bool:
        return any(k == "body" for k, _ in self.parts)

    def signature_lines(self) -> list:
        """Short lines at the end of the letter (before any P.S.)."""
        out = []
        for k, b in self.parts:
            if k == "indented":
                out.extend(l.strip() for l in b.split("\n") if l.strip())
        return out

    def by_twain(self) -> bool:
        return any(TWAIN_SIGNATURE.match(l) for l in self.signature_lines())

    def text(self) -> str:
        out = []
        if self.dateline:
            out.append(self.dateline)
        for k, b in self.parts:
            if k == "indented":
                out.append("\n".join(l.strip() for l in b.split("\n") if l.strip()))
            else:
                out.append("\n".join(l.rstrip() for l in b.split("\n")))
        text = "\n\n".join(out)
        # Paine's bracketed notes ("[Written across the face of the last page.]").
        text = re.sub(r"\s*\[[^\]]{0,400}\]", "", text)
        return text.strip() + "\n"

    def date(self):
        for source in (self.dateline, " ".join(b for _, b in self.parts[:1])):
            m = DATE.search(source)
            if m:
                y = int(m.group(3))
                y = y + 1800 if y < 100 else y
                if 1835 <= y <= 1910:
                    return y, MONTHS[m.group(1)[:3].lower()], int(m.group(2))
            m = YEAR.search(source)
            if m:
                return int(m.group(1)), None, None
        return None


def split_volume(text: str, volume: int) -> list:
    letters = []
    current = None
    for block in blocks(body_of(text)):
        k = kind(block)
        if k in ("separator", "commentary"):
            current = None
            continue
        if k == "recipient":
            current = Letter(" ".join(block.split())[3:].rstrip(":"), volume)
            letters.append(current)
            continue
        if k == "indented" and current is not None and current.has_body() and DATE.search(block):
            # A new dateline after a finished letter starts the next one
            # (several letters to the same person in a row).
            if current.by_twain():
                current = Letter(current.recipient, volume)
                letters.append(current)
        if current is not None and current.by_twain() and k == "body" and not POSTSCRIPT.match(block):
            current = None
            continue
        if current is None:
            if k == "indented":
                current = Letter("", volume)
                letters.append(current)
            else:
                continue
        current.add(k, block)
    return letters


def slug(s: str, n: int = 50) -> str:
    s = re.sub(r"[^\w\s.-]", "", s, flags=re.UNICODE)
    return re.sub(r"\s+", " ", s).strip()[:n].rstrip(" .")


SELF_TEST = """*** START OF THE PROJECT GUTENBERG EBOOK ***

     Paine's commentary, indented by five spaces, must be dropped.

*****

To Mrs. Jane Clemens, in St. Louis:

                                        NEW YORK, June 7th, 1867.

DEAR FOLKS,--I am off to sea tomorrow and glad of it. The Quaker City is
a fine ship, and the passengers are pious enough to scare a sailor. I
shall write from Gibraltar if the mail allows it, and from Naples if it
does not. Tell Orion the book will sell, whatever he says about it.

                              Yrs.
                                   SAM.

P. S. Burn this letter.

Howells answered at once. This unindented commentary must be dropped
because it follows the signature and is not a postscript at all.

*****

To Mark Twain, from W. D. Howells:

                                        BOSTON, May 1, 1880.

MY DEAR CLEMENS,--A letter by someone else, which must never be kept as
Twain's writing even though it sits among his letters in the volume and
is long enough to pass the minimum length of the splitter by far.

                              Yours,
                                   W. D. H.

*** END OF THE PROJECT GUTENBERG EBOOK ***
"""


def self_test() -> int:
    letters = [l for l in split_volume(SELF_TEST, 2) if l.has_body()]
    kept = [l for l in letters if l.by_twain()]
    assert len(letters) == 2 and len(kept) == 1, [l.recipient for l in letters]
    text = kept[0].text()
    assert text.startswith("NEW YORK, June 7th, 1867.\n\nDEAR FOLKS"), text
    assert "P. S. Burn this letter." in text, text
    assert "commentary" not in text and "Howells answered" not in text, text
    assert kept[0].recipient == "Mrs. Jane Clemens, in St. Louis", kept[0].recipient
    assert kept[0].date() == (1867, 6, 7), kept[0].date()
    print("self-test passed")
    return 0


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--self-test", action="store_true", help="check the splitter on a built-in snippet")
    p.add_argument("--out", type=Path, help="output folder (outside the repo)")
    p.add_argument("--source", type=Path, help="folder with the six volume .txt files")
    p.add_argument("--cache", type=Path, default=Path.home() / ".cache" / "personal-ai" / "twain-letters")
    p.add_argument("--min-words", type=int, default=60)
    args = p.parse_args()
    if args.self_test:
        return self_test()
    if not args.out:
        p.error("--out is required")

    if args.source:
        paths = sorted(args.source.glob("*.txt"))
    else:
        paths = download(args.cache)
    stats = {"kept": 0, "not_twain": 0, "too_short": 0}
    out_counts = {"personal": 0, "business": 0}
    seen = set()
    for path in paths:
        raw = path.read_text(encoding="utf-8", errors="replace")
        m = re.search(r"Volume (\d)", raw[:3000])
        volume = int(m.group(1)) if m else 0
        for letter in split_volume(raw, volume):
            if not letter.has_body():
                continue
            if not letter.by_twain():
                stats["not_twain"] += 1
                continue
            text = letter.text()
            if len(text.split()) < args.min_words:
                stats["too_short"] += 1
                continue
            if text in seen:
                continue
            seen.add(text)
            folder = "business" if BUSINESS.search(letter.recipient) else "personal"
            d = letter.date()
            date = (
                f"{d[0]:04d}-{d[1]:02d}-{d[2]:02d}" if d and d[1] else f"{d[0]:04d}" if d else f"vol{volume}"
            )
            who = slug(letter.recipient) or "unknown"
            out_counts[folder] += 1
            name = f"{date} to {who} ({out_counts[folder]:03d}).md"
            dest = args.out / folder / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text(text, encoding="utf-8")
            stats["kept"] += 1
    print(
        f"kept {stats['kept']} letters (personal {out_counts['personal']}, business {out_counts['business']}); "
        f"skipped {stats['not_twain']} not signed by Twain, {stats['too_short']} under {args.min_words} words"
    )
    print(f"written to {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
