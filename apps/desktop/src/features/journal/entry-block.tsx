import {
  Copy01Icon,
  Delete02Icon,
  PencilEdit02Icon,
  SquareLock02Icon,
  Tick02Icon,
} from "@hugeicons/core-free-icons";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { toast } from "sonner";

import { Icon, type IconSvgElement } from "@/components/icon";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import type { JournalEntryDto, PrivacyScopeDto } from "@/lib/ipc/bindings";
import { useEditJournalEntry } from "@/lib/ipc/queries";
import { cn } from "@/lib/utils";
import { formatSince, formatTimeAtCapture } from "./dates";
import { EntryActions } from "./entry-actions";
import { scopeHelp, scopeLabel } from "./scope";

export function ScopeBadge({ scope }: { scope: PrivacyScopeDto }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <Badge variant={scope === "private_only" ? "secondary" : "outline"} className="gap-1 text-[10px]">
          <Icon icon={SquareLock02Icon} className="size-2.5" aria-hidden />
          {scopeLabel[scope]}
        </Badge>
      </TooltipTrigger>
      <TooltipContent className="max-w-60">{scopeHelp[scope]}</TooltipContent>
    </Tooltip>
  );
}

/** The current time, refreshed every `ms`, for "28 minutes ago". */
function useNow(ms = 30_000) {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), ms);
    return () => clearInterval(t);
  }, [ms]);
  return now;
}

/**
 * A line from the app (ADR 0008): plain text on the left, no bubble, so it
 * reads apart from the user's own words. Hover shows a remove button.
 */
export function AppQuestion({
  text,
  onRemove,
  children,
}: {
  text: string;
  onRemove?: () => void;
  /** Under the question: a note, e.g. that it is a built-in one. */
  children?: ReactNode;
}) {
  return (
    <div className="group/question flex flex-col gap-1">
      <div className="flex items-start gap-2">
        <p className="text-[0.9375rem]/relaxed text-foreground">
          <span className="sr-only">Question from the app: </span>
          {text}
        </p>
        {onRemove && (
          <Tooltip>
            <TooltipTrigger asChild>
              <Button
                type="button"
                variant="ghost"
                size="icon"
                onClick={onRemove}
                aria-label="Remove this question"
                className="size-6 shrink-0 text-muted-foreground opacity-0 transition-opacity group-hover/question:opacity-100 focus-visible:opacity-100"
              >
                <Icon icon={Delete02Icon} strokeWidth={1.5} className="size-3.5" />
              </Button>
            </TooltipTrigger>
            <TooltipContent>Remove this question (your answer stays)</TooltipContent>
          </Tooltip>
        )}
      </div>
      {children}
    </div>
  );
}

/**
 * One saved entry as part of the day's thread: the app's question (if any)
 * on the left, then the user's words in a bubble on the right, with when,
 * edit, copy, and the menu (visibility, forget).
 */
export function EntryBlock({
  entry,
  highlighted = false,
  onRemoveQuestion,
}: {
  entry: JournalEntryDto;
  highlighted?: boolean;
  onRemoveQuestion?: (id: string) => void;
}) {
  return (
    <article
      id={`entry-${entry.id}`}
      className="flex scroll-mt-6 flex-col gap-6"
      aria-label={entry.question ? "Answered question" : "Journal entry"}
      aria-current={highlighted ? "true" : undefined}
    >
      {entry.question && (
        <AppQuestion
          text={entry.question}
          onRemove={onRemoveQuestion ? () => onRemoveQuestion(entry.id) : undefined}
        />
      )}
      <Answer entry={entry} highlighted={highlighted} />
    </article>
  );
}

function Answer({ entry, highlighted }: { entry: JournalEntryDto; highlighted: boolean }) {
  const [editing, setEditing] = useState(false);
  const now = useNow();

  return (
    <div className="group flex flex-col items-end gap-1.5">
      {editing ? (
        <EditBox entry={entry} onDone={() => setEditing(false)} />
      ) : (
        // pre-wrap: show line breaks exactly as written
        <p
          className={cn(
            "max-w-[85%] rounded-2xl bg-muted px-3.5 py-2 text-[0.9375rem]/relaxed break-words whitespace-pre-wrap",
            highlighted && "ring-2 ring-ring/40 ring-offset-4 ring-offset-background",
          )}
        >
          {entry.text}
        </p>
      )}
      {!editing && (
        <div className="-mr-1.5 flex items-center gap-0.5 text-[0.6875rem] text-muted-foreground opacity-0 transition-opacity duration-150 group-focus-within:opacity-100 group-hover:opacity-100 has-data-[state=open]:opacity-100 motion-reduce:transition-none">
          {/* The menu shows on hover; on the left so the visible icons line up with the bubble. */}
          <EntryActions entry={entry} />
          <time
            dateTime={new Date(entry.createdAtMs).toISOString()}
            title={formatTimeAtCapture(entry.createdAtMs, entry.utcOffsetMinutes)}
            className="mr-1 tabular-nums"
          >
            {formatSince(entry.createdAtMs, entry.utcOffsetMinutes, now)}
          </time>
          {/* Private Only is the default: only a wider scope is worth a badge. */}
          {entry.scope !== "private_only" && (
            <span className="mr-1">
              <ScopeBadge scope={entry.scope} />
            </span>
          )}
          <MetaButton icon={PencilEdit02Icon} label="Edit" onClick={() => setEditing(true)} />
          <CopyButton text={entry.text} />
        </div>
      )}
    </div>
  );
}

function MetaButton({ icon, label, onClick }: { icon: IconSvgElement; label: string; onClick: () => void }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <Button
          type="button"
          variant="ghost"
          size="icon"
          onClick={onClick}
          aria-label={label}
          className="size-6 text-muted-foreground hover:text-foreground"
        >
          <Icon icon={icon} strokeWidth={1.5} className="size-3.5" />
        </Button>
      </TooltipTrigger>
      <TooltipContent>{label}</TooltipContent>
    </Tooltip>
  );
}

function CopyButton({ text }: { text: string }) {
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const t = setTimeout(() => setCopied(false), 1500);
    return () => clearTimeout(t);
  }, [copied]);
  const copy = () =>
    navigator.clipboard
      .writeText(text)
      .then(() => setCopied(true))
      .catch(() => toast.error("Couldn't copy to the clipboard"));
  return (
    <MetaButton icon={copied ? Tick02Icon : Copy01Icon} label={copied ? "Copied" : "Copy"} onClick={copy} />
  );
}

/** The bubble, editable: Enter saves, Shift+Enter adds a line, Esc cancels. */
function EditBox({ entry, onDone }: { entry: JournalEntryDto; onDone: () => void }) {
  const [text, setText] = useState(entry.text);
  const edit = useEditJournalEntry();
  const box = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    const el = box.current;
    if (!el) return;
    el.focus();
    el.setSelectionRange(el.value.length, el.value.length);
  }, []);

  const changed = text !== entry.text;
  const save = () => {
    if (!text.trim() || edit.isPending) return;
    if (!changed) return onDone();
    edit.mutate(
      { id: entry.id, text },
      {
        onSuccess: onDone,
        onError: (e) => toast.error(`Not saved: ${e.message}. Your text is still here.`),
      },
    );
  };

  return (
    <div className="flex w-[85%] flex-col gap-2 rounded-2xl bg-muted p-2 ring-1 ring-foreground/10">
      <textarea
        ref={box}
        value={text}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.preventDefault();
            onDone();
          } else if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
            e.preventDefault();
            save();
          }
        }}
        aria-label="Edit entry"
        className="field-sizing-content max-h-[50vh] min-h-10 w-full resize-none bg-transparent px-1.5 py-1 text-[0.9375rem]/relaxed outline-none"
      />
      <div className="flex items-center justify-end gap-1.5">
        <Button type="button" variant="ghost" size="sm" className="h-7 rounded-full" onClick={onDone}>
          Cancel
        </Button>
        <Button
          type="button"
          size="sm"
          className="h-7 rounded-full"
          onClick={save}
          disabled={!text.trim() || edit.isPending}
        >
          {edit.isPending ? "Saving…" : "Save"}
        </Button>
      </div>
    </div>
  );
}
