import { Badge } from "@/components/ui/badge";
import type { SearchHitDto } from "@/lib/ipc/bindings";
import { formatDay, formatTimeAtCapture } from "./dates";

/** One search hit: when it was written, the snippet with matched words marked, and why it matched. */
export function SearchResultItem({ hit }: { hit: SearchHitDto }) {
  const { entry } = hit;
  return (
    <div className="flex min-w-0 flex-1 flex-col gap-1">
      <div className="flex items-center gap-2 text-xs text-muted-foreground">
        <span>
          {formatDay(entry.localDate)} · {formatTimeAtCapture(entry.createdAtMs, entry.utcOffsetMinutes)}
        </span>
        {hit.matchedByKeyword && (
          <Badge variant="outline" className="text-[10px]">
            words
          </Badge>
        )}
        {hit.matchedByMeaning && (
          <Badge variant="outline" className="text-[10px]">
            meaning
          </Badge>
        )}
      </div>
      <p className="line-clamp-2 text-sm">
        {hit.snippet.map((part, i) =>
          part.highlight ? (
            // biome-ignore lint/suspicious/noArrayIndexKey: snippet parts have no identity beyond their position.
            <mark key={i} className="rounded-sm bg-yellow-200/70 px-0.5 text-inherit dark:bg-yellow-500/30">
              {part.text}
            </mark>
          ) : (
            // biome-ignore lint/suspicious/noArrayIndexKey: as above.
            <span key={i}>{part.text}</span>
          ),
        )}
      </p>
    </div>
  );
}
