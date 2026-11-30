import { Tick02Icon } from "@hugeicons/core-free-icons";
import { cn } from "@/lib/utils";

import { Icon } from "@/components/icon";
import { Button } from "@/components/ui/button";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import type { StyleLabelDto } from "@/lib/ipc/bindings";

import { LABEL_TEXT, LABELS } from "./labels";

const NONE = "none";
const toValue = (label: StyleLabelDto | null) => label ?? NONE;
const fromValue = (v: string) => (v === NONE ? null : (v as StyleLabelDto));

function LabelItems() {
  return (
    <>
      <SelectItem value={NONE}>No label</SelectItem>
      {LABELS.map((l) => (
        <SelectItem key={l} value={l}>
          {LABEL_TEXT[l]}
        </SelectItem>
      ))}
    </>
  );
}

/**
 * The context label of one sample before it is saved. A suggested label is
 * drawn dashed and says so until the owner confirms it or picks another.
 */
export function LabelChip({
  label,
  suggested,
  onChange,
  onConfirm,
}: {
  label: StyleLabelDto | null;
  /** Why it was suggested, while unconfirmed. */
  suggested: string | null;
  /** The owner chose a label (this confirms it). */
  onChange: (label: StyleLabelDto | null) => void;
  onConfirm: () => void;
}) {
  return (
    <div className="flex shrink-0 items-center gap-1">
      <Select value={toValue(label)} onValueChange={(v) => onChange(fromValue(v))}>
        <SelectTrigger
          size="sm"
          aria-label={suggested ? "Context of this sample (suggested)" : "Context of this sample"}
          title={suggested ? `Suggested ${suggested}. Confirm it or choose another.` : undefined}
          className={cn("rounded-full text-xs", suggested && "border-dashed text-muted-foreground")}
        >
          <SelectValue />
          {suggested && <span className="text-[10px] uppercase tracking-wide">suggested</span>}
        </SelectTrigger>
        <SelectContent>
          <LabelItems />
        </SelectContent>
      </Select>
      {suggested && (
        <Button size="icon-xs" variant="ghost" aria-label="Confirm the suggested context" onClick={onConfirm}>
          <Icon icon={Tick02Icon} />
        </Button>
      )}
    </div>
  );
}

/** Set every sample's label at once, and confirm the suggestions the owner has looked at. */
export function BulkLabels({
  unconfirmed,
  onSetAll,
  onConfirmAll,
}: {
  unconfirmed: number;
  onSetAll: (label: StyleLabelDto | null) => void;
  onConfirmAll: () => void;
}) {
  return (
    <div className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
      <span>Each sample keeps the context on its chip.</span>
      <Select value="" onValueChange={(v) => onSetAll(fromValue(v))}>
        <SelectTrigger size="sm" aria-label="Set the context of all samples" className="text-xs">
          <SelectValue placeholder="Set all to…" />
        </SelectTrigger>
        <SelectContent>
          <LabelItems />
        </SelectContent>
      </Select>
      {unconfirmed > 0 && (
        <Button size="xs" variant="outline" onClick={onConfirmAll}>
          <Icon icon={Tick02Icon} />
          {unconfirmed === 1 ? "Confirm 1 suggestion" : `Confirm ${unconfirmed} suggestions`}
        </Button>
      )}
    </div>
  );
}

/** Why Save is disabled while suggestions wait, or `null`. */
export function unconfirmedHint(n: number): string | null {
  if (n === 0) return null;
  return n === 1
    ? "Confirm or change the suggested context to save."
    : `Confirm or change the ${n} suggested contexts to save.`;
}
