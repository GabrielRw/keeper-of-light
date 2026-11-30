// Adapted from shadcn block `sidebar-07` (collapsible="icon"), wired to TanStack Router.
import * as React from "react";
import { Link, useRouterState } from "@tanstack/react-router";
import { LockIcon, SearchIcon, SparklesIcon } from "lucide-react";

import { sections } from "@/components/nav";
import { ThemeToggle } from "@/components/theme-toggle";
import {
  Sidebar,
  SidebarContent,
  SidebarFooter,
  SidebarGroup,
  SidebarGroupLabel,
  SidebarHeader,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarRail,
} from "@/components/ui/sidebar";
import { Kbd } from "@/components/ui/kbd";

export function AppSidebar({
  onOpenCommand,
  ...props
}: React.ComponentProps<typeof Sidebar> & { onOpenCommand: () => void }) {
  const pathname = useRouterState({ select: (s) => s.location.pathname });

  return (
    <Sidebar collapsible="icon" {...props}>
      <SidebarHeader>
        <SidebarMenu>
          <SidebarMenuItem>
            <SidebarMenuButton size="lg" asChild>
              <Link to="/welcome">
                <div className="flex aspect-square size-8 items-center justify-center rounded-lg bg-sidebar-primary text-sidebar-primary-foreground">
                  <SparklesIcon className="size-4" />
                </div>
                <div className="grid flex-1 text-left text-sm leading-tight">
                  <span className="truncate font-medium">Personal AI</span>
                  <span className="truncate text-xs text-muted-foreground">Local only</span>
                </div>
              </Link>
            </SidebarMenuButton>
          </SidebarMenuItem>
          <SidebarMenuItem>
            <SidebarMenuButton tooltip="Search (⌘K)" onClick={onOpenCommand}>
              <SearchIcon />
              <span>Search</span>
              <Kbd className="ml-auto">⌘K</Kbd>
            </SidebarMenuButton>
          </SidebarMenuItem>
        </SidebarMenu>
      </SidebarHeader>
      <SidebarContent>
        <SidebarGroup>
          <SidebarGroupLabel>Workspace</SidebarGroupLabel>
          <SidebarMenu>
            {sections.map((s) => (
              <SidebarMenuItem key={s.to}>
                <SidebarMenuButton asChild tooltip={s.title} isActive={pathname.startsWith(s.to)}>
                  <Link to={s.to}>
                    <s.icon />
                    <span>{s.title}</span>
                  </Link>
                </SidebarMenuButton>
              </SidebarMenuItem>
            ))}
          </SidebarMenu>
        </SidebarGroup>
      </SidebarContent>
      <SidebarFooter>
        <div className="flex items-center gap-2 px-2 text-xs text-muted-foreground group-data-[collapsible=icon]:hidden">
          <LockIcon className="size-3" /> Everything stays on this Mac
        </div>
        <ThemeToggle />
      </SidebarFooter>
      <SidebarRail />
    </Sidebar>
  );
}
