import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { ProfilePicker } from "./profile-picker";

/** What the fake backend does with a new name; `calls` records the names. */
const backend = vi.hoisted(() => ({
  calls: [] as string[],
  create: async (_name: string): Promise<unknown> => null,
}));
vi.mock("@/lib/ipc/bindings", () => ({
  commands: {
    createWritingProfile: async (name: string) => {
      backend.calls.push(name);
      return backend.create(name);
    },
  },
}));
vi.mock("sonner", () => ({ toast: { success: vi.fn(), error: vi.fn() } }));

// Radix Select needs these in jsdom.
Element.prototype.hasPointerCapture ??= () => false;
Element.prototype.releasePointerCapture ??= () => {};
Element.prototype.scrollIntoView ??= () => {};

const PROFILES = [
  { id: "me", name: "Me", sampleCount: 3, demoKey: null },
  { id: "work", name: "Work", sampleCount: 0, demoKey: null },
  { id: "ben", name: "Benjamin Franklin", sampleCount: 31, demoKey: "franklin" },
];

function renderPicker(onChange = vi.fn(), onManageDemos = vi.fn()) {
  render(
    <QueryClientProvider client={new QueryClient({ defaultOptions: { mutations: { retry: false } } })}>
      <ProfilePicker profiles={PROFILES} value="me" onChange={onChange} onManageDemos={onManageDemos} />
    </QueryClientProvider>,
  );
  return onChange;
}

async function choose(option: string | RegExp) {
  fireEvent.keyDown(screen.getByRole("combobox", { name: "Writing profile" }), { key: "Enter" });
  fireEvent.click(await screen.findByRole("option", { name: option }));
}

beforeEach(() => {
  backend.calls = [];
});

describe("ProfilePicker", () => {
  it("switches to another profile", async () => {
    const onChange = renderPicker();
    await choose("Work");
    expect(onChange).toHaveBeenCalledWith("work");
  });

  it("marks demo profiles and opens the demo people dialog", async () => {
    const onChange = vi.fn();
    const onManageDemos = vi.fn();
    renderPicker(onChange, onManageDemos);
    await choose(/^Benjamin Franklin\s*Demo$/);
    expect(onChange).toHaveBeenCalledWith("ben");
    await choose("Demo people…");
    expect(onManageDemos).toHaveBeenCalled();
    expect(onChange).toHaveBeenCalledTimes(1);
  });

  it("creates a profile and selects it", async () => {
    backend.create = async () => ({ id: "side", name: "Side project", sampleCount: 0 });
    const onChange = renderPicker();
    await choose("New profile…");
    fireEvent.change(await screen.findByRole("textbox", { name: "Profile name" }), {
      target: { value: "Side project" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Create profile" }));
    await waitFor(() => expect(onChange).toHaveBeenCalledWith("side"));
    expect(backend.calls).toEqual(["Side project"]);
  });

  it("shows why a name was refused and keeps the dialog open", async () => {
    // An IpcError as the backend sends it: a plain object.
    backend.create = async () => {
      throw { kind: "invalid", message: "a profile with this name already exists" };
    };
    const onChange = renderPicker();
    await choose("New profile…");
    fireEvent.change(await screen.findByRole("textbox", { name: "Profile name" }), {
      target: { value: "work" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Create profile" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("already exists");
    expect(onChange).not.toHaveBeenCalled();
  });
});
