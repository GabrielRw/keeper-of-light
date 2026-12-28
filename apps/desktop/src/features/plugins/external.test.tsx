import { act, fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { ExternalPluginCards, PluginFrame } from "@/features/plugins/external";
import type { PluginManifest } from "@/lib/ipc/plugins";
import { ThemeProvider, useTheme } from "@/lib/theme";

const pluginCall = vi.fn(async (_id: string, _call: unknown): Promise<unknown> => ({ ok: null }));

vi.mock("@/lib/ipc/plugins", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@/lib/ipc/plugins")>()),
  pluginCall: (id: string, call: unknown) => pluginCall(id, call),
  useInstalledPlugins: () => ({ data: installed }),
  useRemovePlugin: () => ({ isPending: false, mutate: vi.fn() }),
}));

// jsdom has no matchMedia, which the theme reads.
vi.stubGlobal("matchMedia", () => ({
  matches: false,
  addEventListener: () => {},
  removeEventListener: () => {},
}));

let installed: PluginManifest[] = [];

const plugin = {
  id: "com.example.notes",
  name: "Notes",
  version: "1.0.0",
  page: "ui/index.html",
} as unknown as PluginManifest;

function frame(): HTMLIFrameElement {
  return screen.getByTitle("Notes") as HTMLIFrameElement;
}

function send(from: HTMLIFrameElement) {
  act(() => {
    window.dispatchEvent(
      new MessageEvent("message", {
        data: { keeper: 1, id: 1, call: { op: "storage.get", key: "a" } },
        source: from.contentWindow,
      }),
    );
  });
}

describe("PluginFrame", () => {
  beforeEach(() => pluginCall.mockClear());

  it("relays its page's calls under the frame's own plugin id", () => {
    render(<PluginFrame plugin={plugin} />, { wrapper: ThemeProvider });
    fireEvent.load(frame());
    send(frame());
    expect(pluginCall).toHaveBeenCalledWith("com.example.notes", { op: "storage.get", key: "a" });
  });

  it("closes the bridge once the frame leaves its first page", () => {
    render(<PluginFrame plugin={plugin} />, { wrapper: ThemeProvider });
    const first = frame();
    fireEvent.load(first);
    fireEvent.load(first);
    send(first);
    expect(pluginCall).not.toHaveBeenCalled();
    expect(screen.queryByTitle("Notes")).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Reopen Notes" }));
    fireEvent.load(frame());
    send(frame());
    expect(pluginCall).toHaveBeenCalledTimes(1);
  });
});

function DarkButton() {
  const { setTheme } = useTheme();
  return (
    <button type="button" onClick={() => setTheme("dark")}>
      dark
    </button>
  );
}

describe("the app's theme in a plugin page", () => {
  it("opens with the app's theme and hears of a change without reloading", () => {
    localStorage.setItem("personal-ai.theme", "light");
    render(
      <ThemeProvider>
        <PluginFrame plugin={plugin} />
        <DarkButton />
      </ThemeProvider>,
    );
    const src = frame().src;
    expect(src).toMatch(/#theme=light$/);
    const post = vi.spyOn(frame().contentWindow as Window, "postMessage");
    fireEvent.click(screen.getByRole("button", { name: "dark" }));
    expect(post).toHaveBeenCalledWith({ keeper: 1, theme: "dark" }, "*");
    expect(frame().src).toBe(src);
    localStorage.removeItem("personal-ai.theme");
  });
});

describe("ExternalPluginCards", () => {
  const withPermission = (code: string) =>
    ({ ...plugin, page: null, permissions: [{ code, description: code }] }) as unknown as PluginManifest;

  it("says which answers go with a plugin that keeps notes", () => {
    installed = [withPermission("notes.write")];
    render(<ExternalPluginCards />);
    expect(screen.getByText(/also removes its copies of your notes/)).toBeInTheDocument();
  });

  it("says nothing about notes for other plugins", () => {
    installed = [withPermission("storage")];
    render(<ExternalPluginCards />);
    expect(screen.queryByText(/copies of your notes/)).toBeNull();
  });
});
