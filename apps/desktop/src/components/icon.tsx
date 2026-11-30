import { HugeiconsIcon, type HugeiconsIconProps, type IconSvgElement } from "@hugeicons/react";

export type { IconSvgElement };

/**
 * Every icon in the app renders through here, from the free Hugeicons set
 * (`@hugeicons/core-free-icons`). Size and colour come from classes
 * (`size-4`, `text-muted-foreground`, …) as before; the stroke defaults to 2
 * to match the weight the UI had with Lucide. Icons are decorative unless
 * given an `aria-label`.
 */
export function Icon({ strokeWidth = 2, ...props }: HugeiconsIconProps) {
  const labelled = props["aria-label"] !== undefined || props["aria-labelledby"] !== undefined;
  return <HugeiconsIcon aria-hidden={labelled ? undefined : true} strokeWidth={strokeWidth} {...props} />;
}
