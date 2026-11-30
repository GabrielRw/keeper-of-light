import { Badge } from "@/components/ui/badge";
import type { MemoryKindDto } from "@/lib/ipc/bindings";

import { KIND_LABEL, isHypothesis } from "./kinds";

/** Kind of a memory; interpretations are visibly marked as hypotheses. */
export function KindBadge({ kind }: { kind: MemoryKindDto }) {
  return isHypothesis(kind) ? (
    <Badge
      variant="outline"
      className="shrink-0 border-dashed"
      title="A reading between the lines, not a fact"
    >
      Hypothesis
    </Badge>
  ) : (
    <Badge variant="secondary" className="shrink-0">
      {KIND_LABEL[kind]}
    </Badge>
  );
}
