import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { StorageChooser } from "./storage-card";

const calls: string[] = [];
let failMove: string | null = null;

const folder = (target: string, action: string, bytes: number, external: boolean) => ({
  current: "/app-data/x",
  target,
  action,
  bytes,
  external,
});

vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {
    onmessage: (m: unknown) => void = () => {};
  },
}));

vi.mock("@/lib/ipc/bindings", () => ({
  commands: {
    appInfo: async () => ({
      dataDir: "/app-data/library",
      modelsDir: "/app-data/models",
      chosenDataDir: null,
      chosenModelsDir: null,
      modelsReachable: true,
      library: { state: "ready" },
    }),
    pickFolder: async () => "/Volumes/Drive",
    planStorage: async (data: { kind: string }) =>
      data.kind === "default"
        ? {
            data: folder("/app-data/library", "stay", 0, false),
            models: folder("/app-data/models", "stay", 0, false),
          }
        : {
            data: folder("/Volumes/Drive/Keeper of Light AI/library", "copy", 2_000_000, true),
            models: folder("/Volumes/Drive/Keeper of Light AI/models", "copy", 3_000_000_000, true),
          },
    moveStorage: async (
      _d: unknown,
      _m: unknown,
      keepOld: boolean,
      channel: { onmessage: (m: unknown) => void },
    ) => {
      calls.push(`move(keepOld=${keepOld})`);
      channel.onmessage({ doneBytes: 1, totalBytes: 2, file: "library.db" });
      if (failMove) throw { kind: "unavailable", message: failMove };
      return null;
    },
    restartApp: async () => {
      calls.push("restart");
    },
  },
}));

function renderChooser() {
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  return render(
    <QueryClientProvider client={qc}>
      <StorageChooser open onOpenChange={() => {}} />
    </QueryClientProvider>,
  );
}

describe("StorageChooser", () => {
  beforeEach(() => {
    calls.length = 0;
    failMove = null;
  });

  it("proposes nothing until a folder is picked", async () => {
    renderChooser();
    expect(await screen.findAllByText("stays where it is")).toHaveLength(2);
    expect(screen.getByRole("button", { name: "Move and restart" })).toBeDisabled();
  });

  it("shows what will be copied, warns about the drive, then moves and restarts", async () => {
    renderChooser();
    fireEvent.click(await screen.findByRole("button", { name: "Choose…" }));
    expect(await screen.findByText(/copies 3\.0 GB to/)).toBeInTheDocument();
    expect(screen.getByText(/Keep it connected while you use the app/)).toBeInTheDocument();
    expect(screen.getByText(/unplugging the drive then closes the app/)).toBeInTheDocument();
    expect(screen.getByText(/old copy is deleted after the app has restarted/)).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: "Move and restart" }));
    await waitFor(() => expect(calls).toEqual(["move(keepOld=false)", "restart"]));
  });

  it("keeps the dialog open with the reason when the move fails", async () => {
    failMove = "could not copy library.db: disk full. Nothing was changed";
    renderChooser();
    fireEvent.click(await screen.findByRole("button", { name: "Choose…" }));
    fireEvent.click(await screen.findByLabelText(/Keep the old copy/));
    fireEvent.click(screen.getByRole("button", { name: "Move and restart" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Nothing was changed");
    expect(calls).toEqual(["move(keepOld=true)"]);
  });
});
