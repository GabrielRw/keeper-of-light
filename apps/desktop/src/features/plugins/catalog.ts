import { useSyncExternalStore } from "react";

import type { IconSvgElement } from "@/components/icon";

/** The pages of plugins. None in this build, so no route is possible. */
export type PluginRoute = never;

/** A plugin from the store: separate from the core app, added on demand. */
export type Plugin = {
  id: string;
  name: string;
  /** Its page, shown under Plugins in the sidebar once added. */
  to: PluginRoute;
  icon: IconSvgElement;
  /** One line for the store card. */
  summary: string;
  /** What it does and what it touches, for the store card. */
  details: string[];
};

/** No plugin ships in this build: the store shows an empty state. */
export const PLUGINS: Plugin[] = [];

export const pluginById = (id: string) => PLUGINS.find((p) => p.id === id);

// Which plugins are added. A preference of this Mac, like the theme.
const STORAGE_KEY = "personal-ai.plugins";
const listeners = new Set<() => void>();
let cache: string[] | null = null;

function read(): string[] {
  if (cache) return cache;
  let ids: string[] = [];
  try {
    const raw = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "[]");
    if (Array.isArray(raw)) ids = raw.filter((x): x is string => typeof x === "string" && !!pluginById(x));
  } catch {
    /* storage unavailable or unreadable: nothing added */
  }
  cache = ids;
  return ids;
}

function write(ids: string[]) {
  cache = ids;
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(ids));
  } catch {
    /* storage unavailable: kept for this session */
  }
  for (const l of listeners) l();
}

export function setPluginAdded(id: Plugin["id"], added: boolean) {
  const ids = read().filter((x) => x !== id);
  write(added ? [...ids, id] : ids);
}

/** Forget the cached list (tests). */
export function resetPluginsForTests() {
  cache = null;
}

const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => listeners.delete(l);
};

/** The added plugins, in store order. */
export function useAddedPlugins(): Plugin[] {
  const ids = useSyncExternalStore(subscribe, read);
  return PLUGINS.filter((p) => ids.includes(p.id));
}
