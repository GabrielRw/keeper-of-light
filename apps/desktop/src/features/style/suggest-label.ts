// A suggested context label for a sample being imported, from cheap signals
// only: the file and folder names, the length, hashtags and line shapes. No
// model runs here (the owner keeps the local models free for other work).
//
// A suggestion is only ever shown on the sample's label chip, marked as a
// suggestion, and is never saved until the owner confirms or changes it: a
// profile trained on wrongly labelled samples is quietly wrong. When the
// signals are weak (a short plain text could be a text message or a post on
// X), nothing is suggested.

import type { StyleLabelDto } from "@/lib/ipc/bindings";

export type LabelSuggestion = { label: StyleLabelDto; reason: string };

/** Words in a file or folder name that point to a context. Checked in this order. */
const NAME_HINTS: [RegExp, StyleLabelDto][] = [
  [/\b(linked ?in|professional|cover letters?|resumes?|cv)\b/, "professional"],
  [/^x$|\bx (posts?|threads?)\b|\b(twitter|tweets?|bluesky|mastodon|threads|instagram|social)\b/, "social"],
  [/\b(essays?|blog|blog posts?|articles?|newsletters?|substack)\b/, "essays"],
  [/\b(sms|imessages?|whatsapp|texts?|text messages?|messages|telegram|chats?)\b/, "text_messages"],
  [/\b(conversations?|transcripts?|interviews?)\b/, "conversations"],
];

function words(segment: string): string {
  return segment
    .toLowerCase()
    .replace(/([a-z])([0-9])/g, "$1 $2")
    .replace(/[^a-z0-9]+/g, " ")
    .trim();
}

function fromName(path: string): LabelSuggestion | null {
  const parts = path.split(/[\\/]/).filter(Boolean);
  if (parts.length === 0) return null;
  const file = parts[parts.length - 1];
  const dot = file.lastIndexOf(".");
  const stem = dot > 0 ? file.slice(0, dot) : file;
  // The file name first, then the nearest folder outwards.
  const segments: [string, string][] = [
    [stem, "from the file name"],
    ...parts
      .slice(0, -1)
      .reverse()
      .map((folder): [string, string] => [folder, `from the folder “${folder}”`]),
  ];
  for (const [segment, reason] of segments) {
    const w = words(segment);
    for (const [pattern, label] of NAME_HINTS) if (pattern.test(w)) return { label, reason };
  }
  return null;
}

const HASHTAG = /(^|\s)#[\p{L}\p{N}_]+/gu;
/** "12:04 …", "[12:04] …" or "Name: …" at the start of a line. */
const CHAT_LINE = /^\s*(\[?\d{1,2}[:.]\d{2}\]?\s|[\p{L}][\p{L} .'-]{0,30}:\s)/u;

function fromText(text: string): LabelSuggestion | null {
  const t = text.trim();
  if (!t) return null;
  const lines = t.split(/\r?\n/).filter((l) => l.trim() !== "");
  if (lines.length >= 3 && lines.filter((l) => CHAT_LINE.test(l)).length / lines.length >= 0.6)
    return { label: "text_messages", reason: "it reads like a chat log" };
  const hashtags = (t.match(HASHTAG) ?? []).length;
  if (hashtags > 0 && t.length <= 280) return { label: "social", reason: "short with hashtags" };
  if (hashtags > 0 && t.length <= 3000) return { label: "professional", reason: "a post with hashtags" };
  const paragraphs = t.split(/\n[ \t]*\n/).filter((p) => p.trim() !== "").length;
  if (t.length >= 4000 && paragraphs >= 4) return { label: "essays", reason: "long, in paragraphs" };
  return null;
}

/** A label to suggest for a sample, or `null` when the signals are too weak. */
export function suggestLabel(path: string | null, text: string): LabelSuggestion | null {
  return (path ? fromName(path) : null) ?? fromText(text);
}
