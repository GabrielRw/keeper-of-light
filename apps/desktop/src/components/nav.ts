import {
  BookOpen01Icon,
  BotIcon,
  Calendar03Icon,
  PaintBoardIcon,
  PencilEdit02Icon,
  Settings02Icon,
  Store01Icon,
} from "@hugeicons/core-free-icons";
import type { IconSvgElement } from "@/components/icon";
import type { PluginRoute } from "@/features/plugins/catalog";

/** The product surfaces that have a route, with their ⌘ shortcuts (command palette). */
export const sections = [
  { title: "Today", to: "/today", icon: PencilEdit02Icon, shortcut: "1" },
  { title: "Calendar", to: "/calendar", icon: Calendar03Icon, shortcut: "6" },
  { title: "Library", to: "/library", icon: BookOpen01Icon, shortcut: "2" },
  { title: "Style Studio", to: "/style-studio", icon: PaintBoardIcon, shortcut: "3" },
  { title: "My agents", to: "/agent", icon: BotIcon, shortcut: "4" },
  { title: "Settings", to: "/settings", icon: Settings02Icon, shortcut: "5" },
  { title: "Plugin store", to: "/plugins", icon: Store01Icon, shortcut: "7" },
] as const;

export type Route = (typeof sections)[number]["to"];

/** A sidebar row: a route, or a surface that is planned but not built yet. */
export type NavItem =
  | {
      title: string;
      icon: IconSvgElement;
      to: Route | PluginRoute;
      params?: undefined;
      soon?: undefined;
    }
  | {
      /** A plugin made by someone else (ADR 0018). */
      title: string;
      icon: IconSvgElement;
      to: "/plugins/x/$id";
      params: { id: string };
      soon?: undefined;
    }
  | { title: string; icon: IconSvgElement; to?: undefined; soon: true };

/** `add`: the route the group's + button opens. */
export type NavGroup = { label: string; items: NavItem[]; add?: Route };

const byRoute = (to: Route): NavItem => {
  const s = sections.find((x) => x.to === to);
  if (!s) throw new Error(`No section for ${to}`);
  return { title: s.title, icon: s.icon, to };
};

/** The sidebar, top to bottom. Search sits first in Workspace and opens the palette. */
export const groups: NavGroup[] = [
  {
    label: "Workspace",
    items: [byRoute("/today"), byRoute("/calendar")],
  },
  {
    label: "Training",
    items: [byRoute("/library"), byRoute("/style-studio")],
  },
  {
    label: "Plugins",
    add: "/plugins",
    items: [byRoute("/agent")],
  },
];

/** What the breadcrumb chip says for each route: the area, then the page. */
export const crumbs: Record<Route, { area: string; icon: IconSvgElement; page?: string }> = {
  "/today": { area: "Journal", icon: PencilEdit02Icon, page: "Today" },
  "/calendar": { area: "Calendar", icon: Calendar03Icon },
  "/library": { area: "Training", icon: BookOpen01Icon, page: "Library" },
  "/agent": { area: "Plugins", icon: BotIcon, page: "My agents" },
  "/style-studio": { area: "Training", icon: PaintBoardIcon, page: "Style Studio" },
  "/settings": { area: "Settings", icon: Settings02Icon },
  "/plugins": { area: "Plugins", icon: Store01Icon, page: "Store" },
};
