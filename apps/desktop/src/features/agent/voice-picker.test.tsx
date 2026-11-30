import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { VoicePicker } from "./voice-picker";

Element.prototype.hasPointerCapture ??= () => false;
Element.prototype.releasePointerCapture ??= () => {};
Element.prototype.scrollIntoView ??= () => {};

const PROFILES = [
  { id: "me", name: "Me", sampleCount: 3 },
  { id: "work", name: "Work", sampleCount: 1 },
];

async function choose(trigger: string, option: string) {
  fireEvent.keyDown(screen.getByRole("combobox", { name: trigger }), { key: "Enter" });
  fireEvent.click(await screen.findByRole("option", { name: option }));
}

describe("VoicePicker", () => {
  it("starts in the agent's own voice, with no style to pick", () => {
    render(<VoicePicker profiles={PROFILES} voice={null} onChange={vi.fn()} />);
    expect(screen.getByRole("combobox", { name: "Answer as" })).toHaveTextContent("Agent's own voice");
    expect(screen.queryByRole("combobox", { name: "Style" })).not.toBeInTheDocument();
  });

  it("picks a profile (Texting first), then a style, then back to the agent's voice", async () => {
    const onChange = vi.fn();
    const { rerender } = render(<VoicePicker profiles={PROFILES} voice={null} onChange={onChange} />);
    await choose("Answer as", "Work");
    expect(onChange).toHaveBeenLastCalledWith({ profileId: "work", label: "text_messages" });

    rerender(
      <VoicePicker
        profiles={PROFILES}
        voice={{ profileId: "work", label: "text_messages" }}
        onChange={onChange}
      />,
    );
    await choose("Style", "LinkedIn");
    expect(onChange).toHaveBeenLastCalledWith({ profileId: "work", label: "professional" });

    await choose("Answer as", "Agent's own voice");
    expect(onChange).toHaveBeenLastCalledWith(null);
  });

  it("ignores a remembered profile that no longer exists", () => {
    render(
      <VoicePicker profiles={PROFILES} voice={{ profileId: "gone", label: "essays" }} onChange={vi.fn()} />,
    );
    expect(screen.getByRole("combobox", { name: "Answer as" })).toHaveTextContent("Agent's own voice");
  });
});
