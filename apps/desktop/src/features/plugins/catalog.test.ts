import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it } from "vitest";

import { resetPluginsForTests, setPluginAdded, useAddedPlugins } from "./catalog";

describe("plugin store", () => {
  beforeEach(() => {
    localStorage.clear();
    resetPluginsForTests();
  });

  it("starts with no plugin added", () => {
    const { result } = renderHook(() => useAddedPlugins());
    expect(result.current).toEqual([]);
  });

  it("adding an id that is not in the store adds nothing", () => {
    const { result } = renderHook(() => useAddedPlugins());
    act(() => setPluginAdded("nope", true));
    expect(result.current).toEqual([]);
  });

  it("ignores unknown or broken stored values", () => {
    localStorage.setItem("personal-ai.plugins", '["nope",3]');
    expect(renderHook(() => useAddedPlugins()).result.current).toEqual([]);
    resetPluginsForTests();
    localStorage.setItem("personal-ai.plugins", "{not json");
    expect(renderHook(() => useAddedPlugins()).result.current).toEqual([]);
  });
});
