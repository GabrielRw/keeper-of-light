import { useNavigate } from "@tanstack/react-router";
import {
  ComputerIcon,
  Moon02Icon,
  PencilEdit01Icon,
  Rocket01Icon,
  Sun03Icon,
} from "@hugeicons/core-free-icons";
import { Icon } from "@/components/icon";
import { useEffect, useState } from "react";

import { sections } from "@/components/nav";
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
import { SearchResultItem } from "@/features/journal/search-result";
import { useSearch } from "@/lib/ipc/queries";
import { useTheme } from "@/lib/theme";

/** `value` once it has stopped changing for `ms`. */
function useDebounced<T>(value: T, ms: number): T {
  const [debounced, setDebounced] = useState(value);
  useEffect(() => {
    const t = setTimeout(() => setDebounced(value), ms);
    return () => clearTimeout(t);
  }, [value, ms]);
  return debounced;
}

const matches = (query: string, label: string) => label.toLowerCase().includes(query.trim().toLowerCase());

export function CommandPalette({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const navigate = useNavigate();
  const { setTheme } = useTheme();
  const [query, setQuery] = useState("");
  const debounced = useDebounced(query, 200);
  const search = useSearch(debounced);
  const searching = debounced.trim().length >= 2;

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

  // Start fresh each time the palette opens.
  useEffect(() => {
    if (open) setQuery("");
  }, [open]);

  const run = (fn: () => void) => {
    onOpenChange(false);
    fn();
  };

  const actions = [
    ...sections.map((s) => ({
      key: s.to,
      label: s.title,
      icon: s.icon,
      shortcut: `⌘${s.shortcut}`,
      onSelect: () => navigate({ to: s.to }),
    })),
    {
      key: "welcome",
      label: "Welcome / onboarding",
      icon: Rocket01Icon,
      onSelect: () => navigate({ to: "/welcome" }),
    },
    {
      key: "new",
      label: "New journal entry",
      icon: PencilEdit01Icon,
      onSelect: () => navigate({ to: "/today", search: {} }),
    },
  ].filter((a) => !query.trim() || matches(query, a.label));
  const themes = [
    { key: "light", label: "Light theme", icon: Sun03Icon },
    { key: "dark", label: "Dark theme", icon: Moon02Icon },
    { key: "system", label: "System theme", icon: ComputerIcon },
  ].filter((t) => !query.trim() || matches(query, t.label));

  const hits = searching ? (search.data?.hits ?? []) : [];

  return (
    <CommandDialog open={open} onOpenChange={onOpenChange}>
      {/* We filter ourselves: journal hits are already ranked by Rust. */}
      <Command shouldFilter={false}>
        <CommandInput
          placeholder="Search your journal or type a command…"
          value={query}
          onValueChange={setQuery}
        />
        <CommandList>
          {searching &&
            !search.isFetching &&
            hits.length === 0 &&
            actions.length === 0 &&
            themes.length === 0 && (
              <CommandEmpty>{search.isError ? search.error.message : "Nothing found."}</CommandEmpty>
            )}
          {hits.length > 0 && (
            <CommandGroup
              heading={
                search.data?.usedMeaning ? "Journal" : "Journal · keyword search (meaning search unavailable)"
              }
            >
              {hits.map((hit) => (
                <CommandItem
                  key={hit.entry.id}
                  value={`entry-${hit.entry.id}`}
                  onSelect={() =>
                    run(() =>
                      navigate({ to: "/today", search: { date: hit.entry.localDate, entry: hit.entry.id } }),
                    )
                  }
                  className="items-start"
                >
                  <SearchResultItem hit={hit} />
                </CommandItem>
              ))}
            </CommandGroup>
          )}
          {actions.length > 0 && (
            <>
              {hits.length > 0 && <CommandSeparator />}
              <CommandGroup heading="Go to">
                {actions.map((a) => (
                  <CommandItem key={a.key} value={a.key} onSelect={() => run(a.onSelect)}>
                    <Icon icon={a.icon} />
                    <span>{a.label}</span>
                    {"shortcut" in a && <CommandShortcut>{a.shortcut}</CommandShortcut>}
                  </CommandItem>
                ))}
              </CommandGroup>
            </>
          )}
          {themes.length > 0 && (
            <>
              <CommandSeparator />
              <CommandGroup heading="Theme">
                {themes.map((t) => (
                  <CommandItem
                    key={t.key}
                    value={`theme-${t.key}`}
                    onSelect={() => run(() => setTheme(t.key as "light" | "dark" | "system"))}
                  >
                    <Icon icon={t.icon} /> <span>{t.label}</span>
                  </CommandItem>
                ))}
              </CommandGroup>
            </>
          )}
        </CommandList>
      </Command>
    </CommandDialog>
  );
}
