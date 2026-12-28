import { ArrowUp02Icon, Call02Icon } from "@hugeicons/core-free-icons";
import type { ReactNode, RefObject } from "react";

import { Icon, type IconSvgElement } from "@/components/icon";
import { Button } from "@/components/ui/button";
import { Spinner } from "@/components/ui/spinner";
import { Textarea } from "@/components/ui/textarea";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { cn } from "@/lib/utils";
import { DictationButton } from "./dictation-button";
import { ScopeBadge } from "./entry-block";

/** A card button for something planned but not built yet. */
function SoonButton({ icon, label }: { icon: IconSvgElement; label: string }) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>
        <button
          type="button"
          aria-disabled="true"
          aria-label={`${label} (coming soon)`}
          className="grid size-8 cursor-default place-items-center rounded-full text-foreground/70 outline-none focus-visible:ring-2 focus-visible:ring-ring/50"
        >
          <Icon icon={icon} strokeWidth={1.5} className="size-[1.15rem]" />
        </button>
      </TooltipTrigger>
      <TooltipContent>{label} is coming soon</TooltipContent>
    </Tooltip>
  );
}

/**
 * The writing card of Today (and of pages that write like it, e.g. Save
 * Wisdom): the text box, call (soon), dictation, the save arrow, and the tray
 * under it with the Private Only scope, page-specific actions and the
 * ↩ / ⇧↩ hint. Enter saves; Shift+Enter adds a line.
 */
export function WriteCard({
  boxRef,
  draft,
  setDraft,
  onSave,
  saving,
  busy,
  docked,
  placeholder,
  saveHint,
  error,
  setError,
  tray,
  label = "Journal entry",
}: {
  boxRef: RefObject<HTMLTextAreaElement | null>;
  draft: string;
  setDraft: (text: string) => void;
  onSave: () => void;
  /** Saving (or thinking after a save): the arrow shows a spinner. */
  saving: boolean;
  /** Anything in flight: the arrow is disabled. */
  busy: boolean;
  /** Docked at the bottom under a thread (shorter), or alone on an empty page. */
  docked: boolean;
  placeholder: string;
  /** The save arrow's tooltip, e.g. "Save (↩)". */
  saveHint: string;
  error: string | null;
  setError: (e: string | null) => void;
  /** Page actions in the tray, after the scope badge. */
  tray?: ReactNode;
  /** The text box's accessible name. */
  label?: string;
}) {
  const hasText = draft.trim().length > 0;
  return (
    <section className="flex w-full max-w-[49rem] flex-col gap-4" aria-label="Write">
      <div>
        <div className="relative z-10 rounded-[1.125rem] border border-foreground/15 bg-background shadow-[0_1px_2px_oklch(0_0_0/0.03),0_12px_32px_-18px_oklch(0_0_0/0.18)] transition-[border-color,box-shadow] duration-200 focus-within:border-foreground/25 focus-within:shadow-[0_1px_2px_oklch(0_0_0/0.04),0_16px_40px_-18px_oklch(0_0_0/0.22)]">
          <Textarea
            ref={boxRef}
            value={draft}
            onChange={(e) => {
              setDraft(e.target.value);
              if (error) setError(null);
            }}
            onKeyDown={(e) => {
              // Enter saves (⌘↩ too); Shift+Enter adds a line.
              if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
                e.preventDefault();
                onSave();
              }
            }}
            placeholder={placeholder}
            aria-label={label}
            className={cn(
              "max-h-[40vh] resize-none rounded-none border-0 bg-transparent px-6 pt-5 pb-1 text-[1.0625rem]/relaxed shadow-none placeholder:text-muted-foreground/80 focus-visible:ring-0 md:text-[1.0625rem] dark:bg-transparent",
              docked ? "min-h-14" : "min-h-24",
            )}
          />
          <div className="flex items-center justify-end gap-1 px-3 pb-3">
            <SoonButton icon={Call02Icon} label="Talking it through" />
            <DictationButton
              box={boxRef}
              draft={draft}
              setDraft={setDraft}
              setError={setError}
              disabled={saving}
            />
            <Tooltip>
              <TooltipTrigger asChild>
                {/* span: disabled buttons don't fire hover events */}
                <span
                  className={cn(
                    "overflow-hidden transition-[width,opacity,margin] duration-200 ease-out",
                    hasText || saving ? "ml-1 w-8 opacity-100" : "w-0 opacity-0",
                  )}
                >
                  <Button
                    type="button"
                    onClick={onSave}
                    disabled={!hasText || busy}
                    aria-label="Next"
                    className="size-8 rounded-full p-0 disabled:opacity-60"
                  >
                    {saving ? <Spinner /> : <Icon icon={ArrowUp02Icon} strokeWidth={2} />}
                  </Button>
                </span>
              </TooltipTrigger>
              <TooltipContent>{saveHint}</TooltipContent>
            </Tooltip>
          </div>
        </div>
        <div className="-mt-4 flex min-h-12 items-center gap-2 rounded-b-[1.125rem] border border-t-0 border-foreground/8 bg-tray px-4 pt-5 pb-2 text-xs text-muted-foreground">
          <ScopeBadge scope="private_only" />
          {tray}
          <span className="ml-auto hidden text-muted-foreground/80 sm:inline">
            <kbd className="font-sans">↩</kbd> to save · <kbd className="font-sans">⇧↩</kbd> new line
          </span>
        </div>
      </div>
      {error && (
        <p role="alert" className="px-1 text-sm text-destructive">
          {error}
        </p>
      )}
    </section>
  );
}
