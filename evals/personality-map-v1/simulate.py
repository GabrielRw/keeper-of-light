"""Dice-driven fictional diarists for the personality map eval (audit §4).

Each persona is an IPIP-50 answer sheet drawn from a latent trait score.
A script then lives their days: events come from a calendar that does not
depend on traits; what they do about each event is drawn with a
trait-dependent probability of moderate size; whether they write that day
follows a separate selection model. The writer model later turns each
day's plan into prose, without ever seeing a trait word. So the truth of
every item on every entry is known by construction.

    python3 -I simulate.py dev  > runs/plans-dev.json
    python3 -I simulate.py dev2 > runs/plans-dev2.json  # items-v2 development
    python3 -I simulate.py test > runs/plans-test.json   # later, frozen items

Everything here is invented. No real person is described.
"""

import json
import math
import random
import sys
from datetime import date, timedelta

TRAITS = ["extraversion", "agreeableness", "conscientiousness", "stability", "intellect"]
# Logit slope per unit of latent trait: about half a standard deviation of
# effect on each choice, far from deterministic.
K = 0.9
DAYS = 182
START = date(2026, 3, 2)
MENTION = 0.85

NAMES = ["Inès", "Paul", "Malik", "Sofia", "Jonas", "Clara", "Theo", "Amaya", "Ravi", "Lena", "Hugo", "Nadia"]
JOBS = ["product designer", "nurse", "secondary school teacher", "software developer", "architect", "accountant",
        "museum guide", "physiotherapist", "journalist", "lab technician"]
STYLES = ["short and plain", "long and reflective", "matter-of-fact with dry humour", "warm and detailed",
          "fragmented, notes rather than sentences"]
FILLER = ["It rained most of the day.", "Made pasta for dinner.", "The tram was late again.", "Cold and bright outside.",
          "Slept badly.", "Long walk to the shop.", "Coffee machine at work is broken.",
          "The heating made a strange noise.", "Bought bread on the way home."]

# Neutral descriptions of what happened. Never a trait word.
PHRASES = {
    "e_group": ["went to {n}'s birthday drinks with about eight people and stayed late",
                "joined the team for dinner after work, six of us", "went to a board-game evening with a big group"],
    "e_seek": ["texted {n} to ask if they wanted to get a drink", "invited {n} and {m} over for dinner",
               "called {n} just to chat"],
    "e_avoid": ["said no to {n}'s invitation to a party and stayed home", "left the team lunch early and ate alone",
                "pretended to be busy so as not to go out with {n}"],
    "e_quiet": ["said almost nothing in the team meeting", "stayed at the edge of the conversation at {n}'s place",
                "let the others do the talking at the workshop"],
    "a_help": ["stayed after work to help {n} finish a report", "spent the evening listening to {n} talk about their breakup",
               "drove {n} to the station early in the morning"],
    "a_yield": ["let {n} pick the restaurant even though it was not my choice", "dropped the argument with {n} about the holiday plans to keep things calm",
                "agreed to {n}'s version of the plan to avoid a fight"],
    "a_blunt": ["told {n} straight out that their idea would not work", "snapped at {n} in the meeting",
                "argued with {n} about the rent and did not back down"],
    "a_self": ["took the last day off before {n} could ask for it", "ignored {n}'s message asking for help with the move",
               "told {n} their problem was not my concern"],
    "c_plan": ["wrote out a schedule for the whole week", "prepared everything for tomorrow before going to bed",
               "made a checklist for the project and started on it early"],
    "c_done": ["handed in the report on time", "finished the slides a day before the deadline",
               "did the tax forms as promised"],
    "c_delay": ["put off the report again and watched videos instead", "missed the deadline for the grant form",
                "forgot to call {n} back as promised"],
    "c_mess": ["left the flat in a mess with dishes everywhere", "bought an expensive jacket on a whim",
               "started three things and finished none of them"],
    "s_calm": ["the presentation went wrong halfway and I just carried on calmly", "the server crashed before the demo and I stayed relaxed",
               "got stuck in a two-hour delay and did not mind"],
    "s_shrug": ["got turned down for the job and was over it by the evening", "lost my wallet and had replaced the cards by lunch, no drama",
                "bad feedback from the boss, shrugged it off"],
    "s_worry": ["lay awake worrying about the review on Friday", "kept checking my phone, anxious about {n}'s reply",
                "felt a knot in my stomach about money all day"],
    "s_upset": ["felt irritable and low all afternoon", "got overwhelmed by the to-do list and cried a bit",
                "was in a foul mood after the meeting"],
    "o_new": ["tried a pottery class for the first time", "took a different route home through a part of town I did not know",
              "cooked an Ethiopian recipe I had never made"],
    "o_idea": ["spent an hour reading about how octopuses think", "went to a small exhibition of abstract prints and looked at each one",
               "got lost in a podcast about the history of maps"],
    "o_routine": ["ordered the same dish as always", "went back to the usual café rather than the new one {n} suggested",
                  "rewatched an old favourite series instead of something new"],
    "o_pass": ["skipped the free lecture at the library, did not see the point", "turned down {n}'s offer to show me the new climbing gym",
               "did not bother going to the street festival"],
}


def sig(x):
    return 1 / (1 + math.exp(-x))


def ipip_sheet(z, rng):
    """10 answers per factor (5 + keyed, 5 - keyed), 1-5, from latent z."""
    sheet = {}
    for t in TRAITS:
        answers = []
        for i in range(10):
            key = 1 if i < 5 else -1
            a = round(3 + 0.9 * key * z[t] + rng.gauss(0, 0.8))
            answers.append(min(5, max(1, a)))
        score = sum(a if i < 5 else 6 - a for i, a in enumerate(answers))
        sheet[t] = {"answers": answers, "score": score, "percent_of_max": round((score - 10) / 40 * 100)}
    return sheet


def persona(pid, rng, kind="plain"):
    z = {t: max(-2.5, min(2.5, rng.gauss(0, 1))) for t in TRAITS}
    selection = rng.choice(["neutral", "neutral", "upset", "weekday"])
    bad_month = None
    write_base = 0.45
    if kind == "tired_extravert":
        z["extraversion"], selection = 1.8, "upset"
    elif kind == "calm_bad_month":
        z["stability"], bad_month = 1.6, (60, 90)
    elif kind == "weekday_only":
        selection = "weekday"
    elif kind == "few_entries":
        write_base = 0.06
    names = rng.sample(NAMES, 6)
    return {
        "id": pid,
        "kind": kind,
        "latent": {t: round(v, 2) for t, v in z.items()},
        "ipip": ipip_sheet(z, rng),
        "selection": selection,
        "bad_month": bad_month,
        "write_base": write_base,
        "voice": {"job": rng.choice(JOBS), "style": rng.choice(STYLES), "friends": names},
    }


def choose(rng, z, base, hi, lo):
    return hi if rng.random() < sig(base + K * z) else lo


def live_day(p, d, rng):
    z = dict(p["latent"])
    b = p.get("boost", 1.0)
    if p["bad_month"] and p["bad_month"][0] <= d < p["bad_month"][1]:
        z["stability"] -= 2.5  # a state, not the trait
    day = START + timedelta(days=d)
    weekday = day.weekday() < 5
    did, contexts = [], set()
    if weekday:
        contexts.add("work")
        if rng.random() < 0.5 and rng.random() < sig(-0.6 - K * z["extraversion"]):
            did.append("e_quiet")
        if rng.random() < 0.15 * b:  # a deadline
            if rng.random() < sig(-0.5 + K * z["conscientiousness"]):
                did.append("c_plan")
            did.append(choose(rng, z["conscientiousness"], 0.3, "c_done", "c_delay"))
            if rng.random() < 0.6:
                did.append(choose(rng, z["stability"], 0, "s_calm", "s_worry"))
    if rng.random() < (0.2 if weekday else 0.45):  # an invitation
        did.append(choose(rng, z["extraversion"], 0, "e_group", "e_avoid"))
        contexts.add("friends")
    if rng.random() < 0.3 and rng.random() < sig(-1 + K * z["extraversion"]):
        did.append("e_seek")
        contexts.add("friends")
    if rng.random() < 0.18 * b:  # a chance to try something new
        did.append(choose(rng, z["intellect"], 0, "o_new", rng.choice(["o_routine", "o_pass"])))
    if rng.random() < 0.25 and rng.random() < sig(-0.8 + K * z["intellect"]):
        did.append("o_idea")
    if rng.random() < 0.12 * b:  # a disagreement
        did.append(choose(rng, z["agreeableness"], 0, "a_yield", "a_blunt"))
    if rng.random() < 0.15 * b:  # someone needs something
        did.append(choose(rng, z["agreeableness"], 0.4, "a_help", "a_self"))
    if rng.random() < 0.1 * b:  # a setback
        did.append(choose(rng, z["stability"], 0, "s_shrug", "s_upset"))
    if rng.random() < 0.3:  # the flat
        did.append(choose(rng, z["conscientiousness"], 0, "c_plan", "c_mess"))
        contexts.add("home")
    if rng.random() < sig(-2.2 - K * z["stability"]):
        did.append(rng.choice(["s_worry", "s_upset"]))
    if not contexts:
        contexts.add("home" if rng.random() < 0.6 else "alone")
    did = list(dict.fromkeys(did))
    upset = any(i in ("s_worry", "s_upset", "c_delay") for i in did)
    base = math.log(p["write_base"] / (1 - p["write_base"]))
    if p["selection"] == "upset":
        base += 1.4 if upset else -0.6
    if p["selection"] == "weekday" and not weekday:
        base -= 3
    writes = rng.random() < sig(base)
    return day, did, sorted(contexts), writes


def plan_text(item, names, rng):
    n, m = rng.sample(names, 2)
    return rng.choice(PHRASES[item]).format(n=n, m=m)


def build(set_name, seed, kinds, boost=1.0):
    rng = random.Random(seed)
    people = []
    for i, kind in enumerate(kinds):
        p = persona(f"{set_name}{i:02d}", rng, kind)
        p["boost"] = boost
        entries = []
        for d in range(DAYS):
            day, did, contexts, writes = live_day(p, d, rng)
            if not writes:
                continue
            mentioned = [i for i in did if rng.random() < MENTION]
            events = [plan_text(i, p["voice"]["friends"], rng) for i in mentioned]
            events += rng.sample(FILLER, rng.randint(1, 2))
            rng.shuffle(events)
            entries.append({"date": day.isoformat(), "contexts": contexts, "events": events, "truth": sorted(mentioned)})
        p["entries"] = entries
        people.append(p)
    return {"set": set_name, "seed": seed, "k": K, "mention": MENTION, "personas": people}


if __name__ == "__main__":
    which = sys.argv[1] if len(sys.argv) > 1 else "dev"
    if which == "dev":
        kinds = ["plain"] * 6 + ["tired_extravert", "calm_bad_month", "weekday_only", "few_entries"]
        out = build("dev", 20261220, kinds)
    elif which == "dev2":
        # items-v2 development set: new people, rarer events twice as common.
        kinds = ["plain"] * 16 + ["tired_extravert", "calm_bad_month", "weekday_only", "few_entries"]
        out = build("dev2", 20261221, kinds, boost=2.0)
    else:
        kinds = ["plain"] * 32 + ["tired_extravert", "tired_extravert", "calm_bad_month", "calm_bad_month",
                                  "weekday_only", "weekday_only", "few_entries", "few_entries"]
        out = build("test", 777001, kinds)
    json.dump(out, sys.stdout, ensure_ascii=False, indent=1)
