// Built on the shadcn sidebar primitives (collapsible="icon"), wired to TanStack Router.
import type * as React from "react";
import { Link, useRouterState } from "@tanstack/react-router";
import { Add01Icon, Search01Icon, Settings02Icon } from "@hugeicons/core-free-icons";
import { Icon, type IconSvgElement } from "@/components/icon";

import { groups, type NavItem } from "@/components/nav";
import { useAddedPlugins } from "@/features/plugins/catalog";
import { EXTERNAL_PLUGIN_ICON } from "@/features/plugins/external";
import { useInstalledPlugins } from "@/lib/ipc/plugins";
import { Kbd } from "@/components/ui/kbd";
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupAction,
  SidebarGroupLabel,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarRail,
} from "@/components/ui/sidebar";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";
import { cn } from "@/lib/utils";

/** One row: roomy, thin-stroke icon, a soft rounded highlight when active. */
const row =
  "h-9 gap-3 rounded-lg px-3 text-[0.875rem] text-sidebar-foreground transition-colors duration-150 hover:bg-sidebar-accent/60 data-active:bg-sidebar-accent data-active:font-medium data-active:text-sidebar-accent-foreground group-data-[collapsible=icon]:size-9! group-data-[collapsible=icon]:px-2.5! [&_svg]:size-[1.15rem]";

function RowIcon({ icon }: { icon: IconSvgElement }) {
  return <Icon icon={icon} strokeWidth={1.5} />;
}

export function AppSidebar({
  onOpenCommand,
  ...props
}: React.ComponentProps<typeof Sidebar> & { onOpenCommand: () => void }) {
  const pathname = useRouterState({ select: (s) => s.location.pathname });
  const plugins = useAddedPlugins();
  const { data: external = [] } = useInstalledPlugins();
  // Added plugins sit under Plugins, after My agents; then those made by
  // others that have a page.
  const itemsOf = (label: string, items: NavItem[]): NavItem[] =>
    label === "Plugins"
      ? [
          ...items,
          ...plugins.map((p): NavItem => ({ title: p.name, icon: p.icon, to: p.to })),
          ...external
            .filter((p) => p.page)
            .map(
              (p): NavItem => ({
                title: p.name,
                icon: EXTERNAL_PLUGIN_ICON,
                to: "/plugins/x/$id",
                params: { id: p.id },
              }),
            ),
        ]
      : items;

  return (
    <Sidebar collapsible="icon" className="border-sidebar-border" {...props}>
      <SidebarHeader className="gap-0 px-4 pb-0">
        {/* The window has no title bar: this strip clears the traffic lights and drags the window. */}
        <div data-tauri-drag-region className="h-8 shrink-0" />
      </SidebarHeader>
      <SidebarContent className="gap-4 px-4">
        {groups.map((group, i) => (
          <SidebarGroup key={group.label} className="p-0">
            <SidebarGroupLabel className="h-8 px-1 text-[0.8125rem] font-medium text-sidebar-label">
              {group.label}
            </SidebarGroupLabel>
            {group.add && (
              <Tooltip>
                <TooltipTrigger asChild>
                  <SidebarGroupAction
                    asChild
                    aria-label="Plugin store"
                    className="top-1.5 right-0 size-6 w-6 text-sidebar-label hover:text-sidebar-foreground [&>svg]:size-[1.15rem]"
                  >
                    <Link to={group.add}>
                      <RowIcon icon={Add01Icon} />
                    </Link>
                  </SidebarGroupAction>
                </TooltipTrigger>
                <TooltipContent side="right">Plugin store</TooltipContent>
              </Tooltip>
            )}
            <SidebarMenu className="gap-0.5">
              {i === 0 && (
                <SidebarMenuItem>
                  <SidebarMenuButton tooltip="Search (⌘K)" onClick={onOpenCommand} className={row}>
                    <RowIcon icon={Search01Icon} />
                    <span>Search</span>
                    <Kbd className="ml-auto bg-transparent text-sidebar-label opacity-0 transition-opacity group-hover/menu-button:opacity-100 group-focus-visible/menu-button:opacity-100">
                      ⌘K
                    </Kbd>
                  </SidebarMenuButton>
                </SidebarMenuItem>
              )}
              {itemsOf(group.label, group.items).map((item) => (
                <NavRow key={`${group.label}-${item.title}`} item={item} pathname={pathname} />
              ))}
            </SidebarMenu>
          </SidebarGroup>
        ))}
      </SidebarContent>
      <SidebarFooter className="px-4 pb-4">
        <SidebarMenu>
          <SidebarMenuItem>
            <SidebarMenuButton
              asChild
              tooltip="Settings"
              isActive={pathname.startsWith("/settings")}
              className={row}
            >
              <Link to="/settings">
                <RowIcon icon={Settings02Icon} />
                <span>Settings</span>
              </Link>
            </SidebarMenuButton>
          </SidebarMenuItem>
        </SidebarMenu>
      </SidebarFooter>
      <SidebarRail />
    </Sidebar>
  );
}

function NavRow({ item, pathname }: { item: NavItem; pathname: string }) {
  if (item.soon) {
    // Planned, not built: shown so the shape of the app is visible, but inert.
    return (
      <SidebarMenuItem>
        <Tooltip>
          <TooltipTrigger asChild>
            <SidebarMenuButton
              aria-disabled="true"
              className={cn(
                row,
                "cursor-default text-sidebar-foreground/60 hover:bg-transparent hover:text-sidebar-foreground/60 aria-disabled:pointer-events-auto aria-disabled:opacity-100",
              )}
            >
              <RowIcon icon={item.icon} />
              <span>{item.title}</span>
              <span className="ml-auto text-[0.6875rem] text-sidebar-label opacity-0 transition-opacity group-hover/menu-button:opacity-100 group-focus-visible/menu-button:opacity-100 group-data-[collapsible=icon]:hidden">
                Soon
              </span>
            </SidebarMenuButton>
          </TooltipTrigger>
          <TooltipContent side="right">{item.title} is coming soon</TooltipContent>
        </Tooltip>
      </SidebarMenuItem>
    );
  }
  return (
    <SidebarMenuItem>
      <SidebarMenuButton
        asChild
        tooltip={item.title}
        isActive={pathname.startsWith(item.params ? `/plugins/x/${item.params.id}` : item.to)}
        className={row}
      >
        <Link to={item.to} params={item.params}>
          <RowIcon icon={item.icon} />
          <span>{item.title}</span>
        </Link>
      </SidebarMenuButton>
    </SidebarMenuItem>
  );
}
