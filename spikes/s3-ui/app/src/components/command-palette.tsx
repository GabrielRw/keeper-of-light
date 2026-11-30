import { useEffect } from "react";
import { useNavigate } from "@tanstack/react-router";
import { MonitorIcon, MoonIcon, PenLineIcon, RocketIcon, SunIcon } from "lucide-react";

import { sections } from "@/components/nav";
import { useTheme } from "@/lib/theme";
import {
  Command,
  CommandDialog,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
  CommandSeparator,
  CommandShortcut,
} from "@/components/ui/command";

export function CommandPalette({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const navigate = useNavigate();
  const { setTheme } = useTheme();

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key.toLowerCase() === "k" && (e.metaKey || e.ctrlKey)) {
        e.preventDefault();
        onOpenChange(!open);
      }
    };
    document.addEventListener("keydown", onKey);
    return () => document.removeEventListener("keydown", onKey);
  }, [open, onOpenChange]);

  const run = (fn: () => void) => {
    onOpenChange(false);
    fn();
  };

  return (
    <CommandDialog open={open} onOpenChange={onOpenChange}>
      {/* shadcn 4.x: CommandDialog no longer wraps children in <Command> */}
      <Command>
      <CommandInput placeholder="Type a command or search…" />
      <CommandList>
        <CommandEmpty>No results found.</CommandEmpty>
        <CommandGroup heading="Go to">
          {sections.map((s) => (
            <CommandItem key={s.to} onSelect={() => run(() => navigate({ to: s.to }))}>
              <s.icon />
              <span>{s.title}</span>
              <CommandShortcut>⌘{s.shortcut}</CommandShortcut>
            </CommandItem>
          ))}
          <CommandItem onSelect={() => run(() => navigate({ to: "/welcome" }))}>
            <RocketIcon />
            <span>Welcome / onboarding</span>
          </CommandItem>
        </CommandGroup>
        <CommandSeparator />
        <CommandGroup heading="Actions">
          <CommandItem onSelect={() => run(() => navigate({ to: "/today" }))}>
            <PenLineIcon />
            <span>New journal entry</span>
          </CommandItem>
        </CommandGroup>
        <CommandSeparator />
        <CommandGroup heading="Theme">
          <CommandItem onSelect={() => run(() => setTheme("light"))}>
            <SunIcon /> <span>Light</span>
          </CommandItem>
          <CommandItem onSelect={() => run(() => setTheme("dark"))}>
            <MoonIcon /> <span>Dark</span>
          </CommandItem>
          <CommandItem onSelect={() => run(() => setTheme("system"))}>
            <MonitorIcon /> <span>System</span>
          </CommandItem>
        </CommandGroup>
      </CommandList>
      </Command>
    </CommandDialog>
  );
}
