import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import type { AppInfoDto } from "@/lib/ipc/bindings";
import { AppInfoList } from "./app-info-list";

const info: AppInfoDto = {
  name: "Keeper of Light AI",
  version: "0.1.0",
  host: "Tauri",
  hostVersion: "2.12.5",
  os: "macos",
  arch: "aarch64",
  domainModelVersion: "0.1.0",
  dataDir: "/Users/me/Library/Application Support/com.personalai.desktop/library",
  modelsDir: "/Users/me/Library/Application Support/com.personalai.desktop/models",
  library: { state: "ready" },
  devMode: false,
  modelsReachable: true,
  chosenDataDir: null,
  chosenModelsDir: null,
};

describe("AppInfoList", () => {
  it("shows the library and models folders separately", () => {
    render(<AppInfoList info={info} />);
    expect(screen.getByText(info.dataDir)).toBeInTheDocument();
    expect(screen.getByText(info.modelsDir)).toBeInTheDocument();
    expect(screen.getByText("Tauri")).toBeInTheDocument();
  });
});
