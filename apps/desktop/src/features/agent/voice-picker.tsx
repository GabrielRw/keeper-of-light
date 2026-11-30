import { useCallback, useState } from "react";

import {
  Select,
  SelectContent,
  SelectItem,
  SelectSeparator,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { LABELS } from "@/features/style/labels";
import { STYLE_CARDS } from "@/features/style/readiness";
import type { AgentVoiceDto, StyleLabelDto } from "@/lib/ipc/bindings";
import type { WritingProfile } from "@/lib/ipc/queries";

const KEY = "pai.agent.voice";
const OWN = "__own__";

/** The voice answers are written in: a profile's style, or `null` for the agent's own. */
export type Voice = AgentVoiceDto | null;

function read(): Voice {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return null;
    const v = JSON.parse(raw) as Voice;
    return v && typeof v.profileId === "string" && LABELS.includes(v.label) ? v : null;
  } catch {
    return null;
  }
}

/**
 * The agent's voice, remembered on this Mac. `initial` (from a style card's
 * "Use") wins over the remembered one.
 */
export function useVoice(initial: Voice): [Voice, (v: Voice) => void] {
  const [voice, setVoice] = useState<Voice>(() => initial ?? read());
  const set = useCallback((v: Voice) => {
    setVoice(v);
    try {
      if (v) localStorage.setItem(KEY, JSON.stringify(v));
      else localStorage.removeItem(KEY);
    } catch {
      // Storage unavailable: the choice lasts for this visit only.
    }
  }, []);
  return [voice, set];
}

/**
 * Who the answers sound like: the agent's own voice, or one of the owner's
 * writing profiles in one style (Texting, LinkedIn, Essay, X). The style
 * comes from that profile's samples; a style without samples keeps the
 * agent's own voice.
 */
export function VoicePicker({
  profiles,
  voice,
  onChange,
  disabled,
}: {
  profiles: WritingProfile[];
  voice: Voice;
  onChange: (v: Voice) => void;
  disabled?: boolean;
}) {
  // A remembered profile that was removed falls back to the agent's voice.
  const current =
    voice && LABELS.includes(voice.label) && profiles.some((p) => p.id === voice.profileId) ? voice : null;
  return (
    <div className="flex items-center gap-1.5">
      <Select
        value={current?.profileId ?? OWN}
        disabled={disabled}
        onValueChange={(id) =>
          onChange(id === OWN ? null : { profileId: id, label: current?.label ?? "text_messages" })
        }
      >
        <SelectTrigger
          size="sm"
          className="h-7 border-0 bg-muted/60 text-xs shadow-none"
          aria-label="Answer as"
        >
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value={OWN}>Agent's own voice</SelectItem>
          <SelectSeparator />
          {profiles.map((p) => (
            <SelectItem key={p.id} value={p.id}>
              {p.name}
              {p.demoKey && <span className="text-xs text-muted-foreground">demo</span>}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
      {current && (
        <Select
          value={current.label}
          disabled={disabled}
          onValueChange={(label) => onChange({ ...current, label: label as StyleLabelDto })}
        >
          <SelectTrigger
            size="sm"
            className="h-7 border-0 bg-muted/60 text-xs shadow-none"
            aria-label="Style"
          >
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {STYLE_CARDS.map((c) => (
              <SelectItem key={c.label} value={c.label}>
                {c.title}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      )}
    </div>
  );
}
