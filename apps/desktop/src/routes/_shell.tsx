import { type CSSProperties, useState } from "react";
import { createFileRoute, Link, Outlet, useRouterState } from "@tanstack/react-router";

import { AppSidebar } from "@/components/app-sidebar";
import { CommandPalette } from "@/components/command-palette";
import { HeaderActionsContext } from "@/components/header-actions";
import { Icon } from "@/components/icon";
import { crumbs, sections } from "@/components/nav";
import { PLUGINS } from "@/features/plugins/catalog";
import { SidebarInset, SidebarProvider, useSidebar } from "@/components/ui/sidebar";
import { formatDay } from "@/features/journal/dates";
import { cn } from "@/lib/utils";

export const Route = createFileRoute("/_shell")({ component: Shell });

function Shell() {
  const [commandOpen, setCommandOpen] = useState(false);
  const [actions, setActions] = useState<HTMLElement | null>(null);

  return (
    <SidebarProvider
      style={{ "--sidebar-width": "17rem", "--sidebar-width-icon": "4.25rem" } as CSSProperties}
    >
      <AppSidebar onOpenCommand={() => setCommandOpen(true)} />
      <SidebarInset className="h-svh overflow-hidden">
        <ShellHeader actionsRef={setActions} />
        <HeaderActionsContext.Provider value={actions}>
          {/* Pages that are taller than the window scroll here; full-height views (Today, Calendar, Agent) scroll inside themselves. */}
          <div className="min-h-0 flex-1 overflow-y-auto">
            <Outlet />
          </div>
        </HeaderActionsContext.Provider>
      </SidebarInset>
      <CommandPalette open={commandOpen} onOpenChange={setCommandOpen} />
    </SidebarProvider>
  );
}

/**
 * The window has no title bar: this header drags the window, and moves clear of
 * the traffic lights when the sidebar is collapsed to icons. It shows where you
 * are as a chip ("Journal / Today"); pages put their own controls at the right.
 */
function ShellHeader({ actionsRef }: { actionsRef: (el: HTMLElement | null) => void }) {
  const { state } = useSidebar();
  const location = useRouterState({ select: (s) => s.location });
  const plugin = PLUGINS.find((p) => location.pathname.startsWith(p.to));
  const section = sections.find((s) => location.pathname.startsWith(s.to));
  const crumb = plugin
    ? { area: "Plugins", icon: crumbs["/plugins"].icon, page: plugin.name }
    : section
      ? crumbs[section.to]
      : undefined;
  const date = (location.search as { date?: string }).date;
  const page = section?.to === "/today" && date ? formatDay(date) : crumb?.page;

  return (
    <header
      data-tauri-drag-region
      className={cn("flex h-14 shrink-0 items-center gap-2 px-4", state === "collapsed" && "pl-20")}
    >
      {crumb && section && (
        <nav aria-label="Breadcrumb" className="flex min-w-0 items-center gap-3 text-sm">
          <Link
            to={section.to}
            search={{}}
            className="flex h-9 items-center gap-2 rounded-lg bg-muted/80 px-3 text-foreground/85 transition-colors hover:bg-muted focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:outline-none"
          >
            <Icon icon={crumb.icon} strokeWidth={1.5} className="size-[1.1rem]" />
            <span>{crumb.area}</span>
          </Link>
          {page && (
            <>
              <span aria-hidden className="text-muted-foreground/50">
                /
              </span>
              <span aria-current="page" className="truncate text-muted-foreground">
                {page}
              </span>
            </>
          )}
        </nav>
      )}
      <div ref={actionsRef} data-tauri-drag-region className="ml-auto flex items-center gap-1" />
    </header>
  );
}
