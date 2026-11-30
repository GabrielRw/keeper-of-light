import { BookOpenIcon, BotIcon, NotebookPenIcon, PaletteIcon, Settings2Icon } from "lucide-react";

export const sections = [
  { title: "Today", to: "/today", icon: NotebookPenIcon, shortcut: "1" },
  { title: "Library", to: "/library", icon: BookOpenIcon, shortcut: "2" },
  { title: "Style Studio", to: "/style-studio", icon: PaletteIcon, shortcut: "3" },
  { title: "My Agent", to: "/agent", icon: BotIcon, shortcut: "4" },
  { title: "Settings", to: "/settings", icon: Settings2Icon, shortcut: "5" },
] as const;
