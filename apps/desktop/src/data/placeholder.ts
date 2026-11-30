// SAMPLE DATA for the M0 shell only. Replaced by real IPC data from M1 on.
// Nothing here touches the network.
// Labels match the PrivacyScope domain enum (Product spec §6).
export type Scope = "Private Only" | "Personal Agent" | "Professional" | "Public-Content Approved";

export type JournalMessage = {
  id: string;
  author: "you" | "assistant";
  text: string;
  time: string;
  scope: Scope;
};

export const journalToday: JournalMessage[] = [
  {
    id: "1",
    author: "assistant",
    time: "08:02",
    scope: "Private Only",
    text: "Good morning. What's on your mind today?",
  },
  {
    id: "2",
    author: "you",
    time: "08:04",
    scope: "Private Only",
    text: "Slept badly again. I think the late coffee is the culprit. Big review with the design team at 14:00.",
  },
  {
    id: "3",
    author: "assistant",
    time: "08:04",
    scope: "Private Only",
    text: "Noted. Last week you also mentioned coffee after 4 pm on two bad nights. Want me to keep an eye on that pattern?",
  },
  {
    id: "4",
    author: "you",
    time: "08:06",
    scope: "Private Only",
    text: "Yes please. And remind me to bring the onboarding sketches to the review.",
  },
  {
    id: "5",
    author: "you",
    time: "12:41",
    scope: "Personal Agent",
    text: "Lunch walk by the river. Idea: the Library could group memories by season.",
  },
];

export const librarySources = [
  { id: "s1", title: "Journal — 14 Nov", kind: "Journal session", items: 12, scope: "Private Only" as Scope },
  { id: "s2", title: "Reading notes.md", kind: "File", items: 48, scope: "Private Only" as Scope },
  { id: "s3", title: "Trip to Lisbon", kind: "Journal session", items: 31, scope: "Personal Agent" as Scope },
  { id: "s4", title: "Design principles.pdf", kind: "File", items: 9, scope: "Professional" as Scope },
];

export const memories = [
  {
    id: "m1",
    claim: "Prefers coffee before noon; late coffee correlates with poor sleep.",
    status: "Candidate",
    evidence: 3,
  },
  { id: "m2", claim: "Works on a design team; weekly review on Fridays.", status: "Approved", evidence: 5 },
  { id: "m3", claim: "Enjoys walking by the river at lunch.", status: "Candidate", evidence: 2 },
];
