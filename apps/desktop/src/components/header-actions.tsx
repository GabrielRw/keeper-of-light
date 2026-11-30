import { createContext, type ReactNode, useContext } from "react";
import { createPortal } from "react-dom";

/** Where a page puts its own controls: the right end of the shell header. */
export const HeaderActionsContext = createContext<HTMLElement | null | undefined>(undefined);

/**
 * Renders `children` at the right of the shell header. Outside the shell
 * (tests, previews) they render in place, so nothing is lost.
 */
export function HeaderActions({ children }: { children: ReactNode }) {
  const target = useContext(HeaderActionsContext);
  if (target === undefined) return <div className="flex items-center justify-end gap-1">{children}</div>;
  if (target === null) return null;
  return createPortal(children, target);
}
