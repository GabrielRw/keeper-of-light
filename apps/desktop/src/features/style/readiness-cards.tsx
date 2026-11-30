import { BookOpen01Icon, InformationCircleIcon, BubbleChatIcon } from "@hugeicons/core-free-icons";
import { Icon } from "@/components/icon";
import type { ReactNode } from "react";

import { Button } from "@/components/ui/button";
import { Card, CardContent, CardFooter, CardHeader } from "@/components/ui/card";
import { Progress } from "@/components/ui/progress";
import { Skeleton } from "@/components/ui/skeleton";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import type { StyleLabelDto } from "@/lib/ipc/bindings";
import { useStyleProfiles } from "@/lib/ipc/queries";

import { LABEL_TEXT } from "./labels";
import {
  estimateReadiness,
  READINESS_RULE,
  type Readiness,
  STAGE_TEXT,
  STEADY_SAMPLES,
  STYLE_CARDS,
  type StyleKind,
  samplesByLabel,
} from "./readiness";

/** LinkedIn's "in" mark, drawn simply: the free Hugeicons set is used for UI icons only. */
function LinkedInIcon({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      className={className}
      aria-hidden
    >
      <rect x="3" y="3" width="18" height="18" rx="3" />
      <path d="M8 10.5V16M8 7.5v.01M12 16v-5.5M12 13a2.5 2.5 0 0 1 5 0v3" strokeLinecap="round" />
    </svg>
  );
}

/** X's mark, drawn simply: the free Hugeicons set is used for UI icons only. */
function XLogoIcon({ className }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      className={className}
      aria-hidden
    >
      <path d="M4 4l16 16M20 4L4 20" strokeLinecap="round" />
    </svg>
  );
}

const ICONS: Record<StyleKind, (p: { className?: string }) => ReactNode> = {
  texting: ({ className }) => <Icon icon={BubbleChatIcon} className={className} />,
  linkedin: LinkedInIcon,
  essay: ({ className }) => <Icon icon={BookOpen01Icon} className={className} />,
  x: XLogoIcon,
};

type CardActions = {
  onEditSamples: (label: StyleLabelDto) => void;
  onUse: (label: StyleLabelDto) => void;
  /** A demo profile (ADR 0012): samples can be viewed, not edited. */
  readOnly?: boolean;
};

/** Readiness of each writing style, from the profiles (samples the owner wrote, per context). */
export function ReadinessCards({ profileId, ...actions }: CardActions & { profileId: string }) {
  const profiles = useStyleProfiles(profileId);
  if (profiles.isError) return <p className="text-sm text-destructive">{profiles.error.message}</p>;
  if (profiles.isPending)
    return (
      <div className="grid gap-3 sm:grid-cols-2">
        {STYLE_CARDS.map((c) => (
          <Skeleton key={c.kind} className="h-40 w-full" />
        ))}
      </div>
    );
  const counts = samplesByLabel(profiles.data);
  return (
    <div className="grid gap-3 sm:grid-cols-2">
      {STYLE_CARDS.map((c) => (
        <ReadinessCard key={c.kind} {...c} readiness={estimateReadiness(counts[c.label] ?? 0)} {...actions} />
      ))}
    </div>
  );
}

export function ReadinessCard({
  kind,
  title,
  description,
  label,
  readiness: r,
  onEditSamples,
  onUse,
  readOnly = false,
}: (typeof STYLE_CARDS)[number] & { readiness: Readiness } & CardActions) {
  const KindIcon = ICONS[kind];
  return (
    <Card size="sm" className="text-center">
      <CardHeader className="justify-items-center gap-1.5">
        <div className="flex items-center gap-2">
          <h2 className="text-sm font-semibold">{title}</h2>
          <KindIcon className="size-4 text-muted-foreground" />
        </div>
        <p className="text-xs text-muted-foreground">{description}</p>
      </CardHeader>
      <CardContent className="flex flex-col gap-1.5">
        <Progress
          value={r.progress}
          aria-label={`${title} readiness`}
          aria-valuetext={`${r.samples} of ${STEADY_SAMPLES} samples for a steady style`}
          className="h-1.5"
        />
        <p className="flex items-center justify-center gap-1 text-xs text-muted-foreground">
          {r.samples} approved {r.samples === 1 ? "sample" : "samples"} · {STAGE_TEXT[r.stage]}
          <Tooltip>
            <TooltipTrigger asChild>
              <button
                type="button"
                aria-label="How readiness is estimated"
                className="rounded-sm outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring"
              >
                <Icon icon={InformationCircleIcon} className="size-3" aria-hidden />
              </button>
            </TooltipTrigger>
            <TooltipContent className="text-left">
              {READINESS_RULE} Context: {LABEL_TEXT[label]}.
            </TooltipContent>
          </Tooltip>
        </p>
      </CardContent>
      <CardFooter className="mt-auto justify-center gap-2 border-t-0 bg-transparent pb-(--card-spacing)">
        {r.canUse && (
          <Button size="sm" onClick={() => onUse(label)} title="Talk with the agent in this style">
            Use
          </Button>
        )}
        <Button size="sm" variant="secondary" onClick={() => onEditSamples(label)}>
          {readOnly ? "View Samples" : "Edit Samples"}
        </Button>
      </CardFooter>
    </Card>
  );
}
