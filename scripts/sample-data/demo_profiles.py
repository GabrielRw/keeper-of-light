"""Rebuild the demo writing profiles seed (ADR 0012).

Usage:
    python3 -I scripts/sample-data/demo_profiles.py <folder> crates/bootstrap/demo-profiles/people.json

<folder> holds the plain-text UTF-8 files of Project Gutenberg ebooks 40236,
14062, 887 and 1017 named <number>.txt (from the official mirror, e.g.
https://aleph.pglaf.org/4/0/2/3/40236/40236-0.txt). Only excerpts of the
public-domain text are kept: no Gutenberg header, licence or name.
Every excerpt is copied exactly (italics underscores removed); X maxims are
checked against the source.
"""
import json, re, sys
pg, out = sys.argv[1], sys.argv[2]

def load(n):
    t = open(f"{pg}/{n}.txt", encoding="utf-8-sig").read().replace("\r\n", "\n")
    return [" ".join(p.split()) for p in t.split("\n\n")]

def clean(s):
    s = s.replace("_", "")
    s = re.sub(r"^(GILBERT|VIVIAN|ERNEST|CYRIL)\. ", "", s)
    if s.startswith('"'):  # letters quote every paragraph
        s = s[1:]
        if s.count('"') % 2 == 1 and s.endswith('"'):
            s = s[:-1]
    s = s.replace("* * * * * ", "")
    return s.strip()

def find(ps, phrase):
    hits = [i for i, p in enumerate(ps) if phrase in p]
    assert len(hits) >= 1, phrase
    return hits[0]

def take(ps, start_phrase, n=1, cut=None):
    i = find(ps, start_phrase)
    text = "\n\n".join(clean(p) for p in ps[i:i + n])
    if cut:
        assert cut in text, cut
        text = text[: text.index(cut) + len(cut)]
    return text

F = load(40236)
FLAT = " ".join(" ".join(F).replace("_", "").split())
FR_MEMOIRS = "https://www.gutenberg.org/ebooks/40236"
W_MISC = "https://www.gutenberg.org/ebooks/14062"
W_INT = "https://www.gutenberg.org/ebooks/887"
W_SOUL = "https://www.gutenberg.org/ebooks/1017"

def s(label, title, text, source):
    assert len(text) <= 4000, (title, len(text))
    return {"label": label, "title": title, "text": text, "source": source}

franklin = []
# LinkedIn (professional): Advice to a Young Tradesman (1748), one hint per post.
for title, phrase, n in [
    ("Time is money", "Remember that time is money", 1),
    ("Credit is money", "Remember that credit is money", 1),
    ("Money is prolific", "Remember that money is of the prolific", 1),
    ("The good paymaster", "Remember this saying, The good paymaster", 1),
    ("The sound of your hammer", "The most trifling actions that affect", 2),
    ("Keep an exact account", "Beware of thinking all your own", 1),
    ("Industry and frugality", "In short, the way to wealth, if you desire it", 1),
]:
    franklin.append(s("professional", title, take([clean(p) for p in F], phrase, n), FR_MEMOIRS))
hints = [clean(p) for p in F]
franklin.append(s("professional", "The use of money",
    "\n\n".join(hints[find(hints, "The use of money is all the advantage"):find(hints, "The use of money is all the advantage") + 6]), FR_MEMOIRS))

# X (social): Poor Richard's sayings from The Way to Wealth (1758).
for title, text in [
    ("Time", "Lost time is never found again; and what we call time enough, always proves little enough."),
    ("Early to bed", "Drive thy business, let not that drive thee; and Early to bed and early to rise, makes a man healthy, wealthy, and wise, as Poor Richard says."),
    ("Little strokes", "Little strokes fell great oaks."),
    ("Today", "One to-day is worth two to-morrows, as Poor Richard says; and farther, Never leave that till to-morrow which you can do to-day."),
    ("A small leak", "Many a little makes a mickle. Beware of little expenses; A small leak will sink a great ship, as Poor Richard says"),
    ("Borrowing", "If you would know the value of money, go and try to borrow some; for he that goes a borrowing goes a sorrowing, as Poor Richard says"),
    ("Experience", "Experience keeps a dear school, but fools will learn in no other, as Poor Richard says, and scarce in that; for it is true, We may give advice, but we cannot give conduct."),
    ("Pride", "Pride breakfasted with Plenty, dined with Poverty, and supped with Infamy."),
    ("The sleeping fox", "The sleeping fox catches no poultry"),
    ("The used key", "Sloth, like rust, consumes faster than labour wears; while the used key is always bright"),
]:
    assert text in FLAT, text
    if not text.endswith((".", "!", "?")):
        text += "."
    franklin.append(s("social", title, text, FR_MEMOIRS))

# Texting (text_messages): short letters and notes.
P = [clean(p) for p in F]
franklin += [
    s("text_messages", "No news for you", take(P, "I wrote to you a few days since by a special messenger") , FR_MEMOIRS),
    s("text_messages", "To Mr. Strahan", take(P, "You are a member of Parliament, and one of that majority"), FR_MEMOIRS),
    s("text_messages", "Leaving Europe", take(P, "I cannot quit the coasts of Europe"), FR_MEMOIRS),
    s("text_messages", "Please leave it out", take(P, "During our long acquaintance you have shown", 2), FR_MEMOIRS),
    s("text_messages", "Roast beef at the fort", take(P, "We have enjoyed your roast beef", 2), FR_MEMOIRS),
    s("text_messages", "Well-aired sheets", take(P, "As to our lodging, 'tis on deal feather beds"), FR_MEMOIRS),
    s("text_messages", "Old folks and old trees", take(P, "I wrote a few lines to you yesterday, but omitted"), FR_MEMOIRS),
]

# Essays.
franklin += [
    s("essays", "The Whistle", take(P, "When I was a child of seven years old", 3) + "\n\n" + take(P, "As I grew up, came into the world") + "\n\n" + take(P, "In short, I conceive that great part of the miseries"), FR_MEMOIRS),
    s("essays", "The Ephemera", '"' + take(P, "It was,\" said he, \"the opinion of learned philosophers", 2), FR_MEMOIRS),
    s("essays", "The handsome and deformed leg", take(P, "There are two sorts of people in the world, who, with equal", 2), FR_MEMOIRS),
    s("essays", "On true happiness", take(P, "Reason represents things to us not only as they are", 2), FR_MEMOIRS),
    s("essays", "The waste of life", take(P, "Anergus was a gentleman of a good estate"), FR_MEMOIRS),
    s("essays", "Pleasant dreams", take(P, "As a great part of our life is spent in sleep", 1), FR_MEMOIRS),
]

# Wilde.
M = [clean(p) for p in load(14062)]
start = find(M, "The first duty in life is to be as artificial as possible")
phrases = M[start:start + 45]
def ph(prefix):
    return next(p for p in phrases if p.startswith(prefix))
wilde = [s("social", t, ph(p), W_MISC) for t, p in [
    ("The first duty", "The first duty in life"),
    ("Style", "In all unimportant matters"),
    ("Telling the truth", "If one tells the truth"),
    ("Good resolutions", "There is a fatality about all good resolutions"),
    ("Improbable", "One should always be a little improbable"),
    ("Contradiction", "The well-bred contradict"),
    ("Examinations", "In examinations the foolish"),
    ("Old, middle-aged, young", "The old believe everything"),
    ("A life-long romance", "To love oneself"),
    ("Obscure", "Only the great masters of style"),
]]
I = [clean(p) for p in load(887)]
S = [clean(p) for p in load(1017)]
wilde += [
    s("essays", "Enjoy Nature!", take(I, "Enjoy Nature! I am glad to say"), W_INT),
    s("essays", "Talking about a thing", take(I, "More difficult to do a thing than to talk about it?"), W_INT),
    s("essays", "Converting oneself", take(I, "Ah! it is so easy to convert others"), W_INT),
    s("essays", "A little sincerity", take(I, "A little sincerity is a dangerous thing"), W_INT),
    s("essays", "The use of criticism", take(I, "Hours ago, Ernest, you asked me the use of Criticism"), W_INT),
    s("essays", "Unpractical", take(S, "It will, of course, be said that such a scheme"), W_SOUL),
    s("essays", "Neither pain nor pleasure", take(S, "Nor will man miss it. For what man has sought for"), W_SOUL),
]

people = [
    {
        "key": "franklin",
        "name": "Benjamin Franklin",
        "about": "Printer, scientist and statesman (1706–1790): plain, practical advice with a dry wit.",
        "credit": "Benjamin Franklin (1706–1790). Excerpts from Memoirs of Benjamin Franklin, Vol. II (Harper, 1860).",
        "licence": "Public domain",
        "sources": [{"title": "Memoirs of Benjamin Franklin, Vol. II (1860)", "url": FR_MEMOIRS}],
        "samples": franklin,
    },
    {
        "key": "wilde",
        "name": "Oscar Wilde",
        "about": "Playwright and critic (1854–1900): paradox, epigram and polished argument.",
        "credit": "Oscar Wilde (1854–1900). Excerpts from Miscellanies (1908), Intentions (1891) and The Soul of Man under Socialism (1891).",
        "licence": "Public domain",
        "sources": [
            {"title": "Miscellanies (1908): Phrases and Philosophies for the Use of the Young", "url": W_MISC},
            {"title": "Intentions (1891)", "url": W_INT},
            {"title": "The Soul of Man under Socialism (1891)", "url": W_SOUL},
        ],
        "samples": wilde,
    },
]
json.dump({"people": people}, open(out, "w", encoding="utf-8"), ensure_ascii=False, indent=2)
open(out, "a").write("\n")
for p in people:
    from collections import Counter
    print(p["key"], Counter(x["label"] for x in p["samples"]))
