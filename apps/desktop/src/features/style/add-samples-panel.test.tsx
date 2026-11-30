import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

const commands = vi.hoisted(() => ({
  readSampleFile: vi.fn(),
  importWritingSamples: vi.fn(),
}));
vi.mock("@/lib/ipc/bindings", () => ({ commands }));

import type { StyleLabelDto } from "@/lib/ipc/bindings";

import { AddSamples } from "./add-samples-panel";

// Radix Select needs these in jsdom.
Element.prototype.hasPointerCapture ??= () => false;
Element.prototype.releasePointerCapture ??= () => {};
Element.prototype.scrollIntoView ??= () => {};

function renderPanel(fixedLabel?: StyleLabelDto) {
  const qc = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(
    <QueryClientProvider client={qc}>
      <AddSamples profileId="profile-1" fixedLabel={fixedLabel}>
        <p>existing samples</p>
      </AddSamples>
    </QueryClientProvider>,
  );
}

/** Open a select by keyboard and pick an option. */
async function pick(trigger: HTMLElement, option: string) {
  fireEvent.keyDown(trigger, { key: "Enter" });
  fireEvent.click(await screen.findByRole("option", { name: option }));
}

function paste(text: string, button: string) {
  fireEvent.change(screen.getByLabelText("Paste samples"), { target: { value: text } });
  fireEvent.click(screen.getByRole("button", { name: button }));
}

function drop(files: File[]) {
  fireEvent.drop(screen.getByTestId("sample-drop-zone"), { dataTransfer: { files, types: ["Files"] } });
}

beforeEach(() => {
  commands.readSampleFile.mockReset();
  commands.importWritingSamples.mockReset();
});

describe("AddSamples", () => {
  it("previews a paste split at === lines, and saves nothing until authorship is chosen", async () => {
    renderPanel("essays");
    expect(screen.getByText("existing samples")).toBeTruthy();
    fireEvent.change(screen.getByLabelText("Paste samples"), {
      target: { value: "Premier texte\n===\nDeuxième texte" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Add as 2 samples" }));

    const texts = screen.getAllByLabelText("Sample text") as HTMLTextAreaElement[];
    expect(texts.map((t) => t.value)).toEqual(["Premier texte", "Deuxième texte"]);
    const save = screen.getByRole("button", { name: /Save 2 samples/ });
    expect((save as HTMLButtonElement).disabled).toBe(true);
    expect(commands.importWritingSamples).not.toHaveBeenCalled();

    // Fix one, drop the other.
    fireEvent.change(texts[0], { target: { value: "Premier texte, corrigé" } });
    fireEvent.click(screen.getAllByRole("button", { name: "Remove this sample" })[1]);
    expect(screen.getByRole("button", { name: /Save 1 sample/ })).toBeTruthy();
  });

  it("reads dropped files through the app, previews them and reports refused ones", async () => {
    commands.readSampleFile.mockImplementation(async (name: string) => {
      if (name === "scan.pdf")
        throw {
          kind: "invalidInput",
          message: "it has no text to copy: probably a scan or images of text (no text recognition here)",
        };
      return "Lettre un\n===\nLettre deux";
    });
    renderPanel();
    drop([
      new File(["%PDF-1.7"], "letters.pdf", { type: "application/pdf" }),
      new File(["%PDF-1.7"], "scan.pdf", { type: "application/pdf" }),
      new File(["x"], "notes.docx"),
      new File([], "empty.md"),
    ]);

    // Files are read one after the other; wait for the last one.
    await waitFor(() => expect(screen.getByText(/no text to copy/)).toBeTruthy());
    expect(screen.getAllByLabelText("Sample text")).toHaveLength(2);
    expect(commands.readSampleFile).toHaveBeenCalledTimes(2);
    expect(commands.readSampleFile.mock.calls[0]).toEqual(["letters.pdf", "JVBERi0xLjc="]);
    expect((screen.getAllByLabelText("Sample title") as HTMLInputElement[]).map((i) => i.value)).toEqual([
      "letters (1 of 2)",
      "letters (2 of 2)",
    ]);

    const refused = screen.getByRole("list", { name: "Files not added" });
    expect(within(refused).getByText(/no text to copy/)).toBeTruthy();
    expect(within(refused).getByText(/only \.txt, \.md and \.pdf/)).toBeTruthy();
    expect(within(refused).getByText(/it is empty/)).toBeTruthy();

    // The owner can keep a file whole.
    fireEvent.click(screen.getByRole("button", { name: "Keep as one sample" }));
    expect((screen.getAllByLabelText("Sample text") as HTMLTextAreaElement[]).map((t) => t.value)).toEqual([
      "Lettre un\n===\nLettre deux",
    ]);
  });

  it("adds to one style with the label fixed and named, without chips", async () => {
    commands.importWritingSamples.mockResolvedValue({ imported: [{}, {}], skipped: [] });
    renderPanel("essays");
    expect(screen.getByText("Add Essay samples")).toBeTruthy();
    // Hashtags would suggest another label; with a fixed style nothing is suggested.
    paste("One #tag\n===\nTwo", "Add as 2 samples");
    expect(screen.getByText("Review 2 Essay samples before saving")).toBeTruthy();
    expect(screen.queryAllByLabelText(/Context of this sample/)).toHaveLength(0);

    await pick(screen.getByLabelText("Who wrote these?"), "Me");
    fireEvent.click(screen.getByRole("button", { name: /Save 2 samples/ }));
    await waitFor(() => expect(commands.importWritingSamples).toHaveBeenCalledTimes(1));
    const [profile, uploads, authorship, label] = commands.importWritingSamples.mock.calls[0];
    expect(profile).toBe("profile-1");
    expect(uploads.map((u: { text: string }) => u.text)).toEqual(["One #tag", "Two"]);
    expect([authorship, label]).toEqual(["user", "essays"]);
  });

  it("gives each sample its own chip, and saves a suggestion only once confirmed", async () => {
    commands.readSampleFile.mockResolvedValue("Shipped it #buildinpublic");
    commands.importWritingSamples.mockResolvedValue({ imported: [{}], skipped: [] });
    renderPanel();
    expect(screen.getByText("Add samples")).toBeTruthy();
    drop([new File(["x"], "launch.md")]);
    await waitFor(() => expect(screen.getAllByLabelText("Sample text")).toHaveLength(1));
    paste("running late, sorry!", "Add as sample");

    const suggested = screen.getByLabelText("Context of this sample (suggested)");
    expect(within(suggested).getByText("Social")).toBeTruthy();
    const plain = screen.getByLabelText("Context of this sample");
    expect(within(plain).getByText("No label")).toBeTruthy();

    await pick(screen.getByLabelText("Who wrote these?"), "Me");
    const save = () => screen.getByRole("button", { name: /Save 2 samples/ }) as HTMLButtonElement;
    expect(save().disabled).toBe(true);
    expect(screen.getByText("Confirm or change the suggested context to save.")).toBeTruthy();

    fireEvent.click(screen.getByRole("button", { name: "Confirm the suggested context" }));
    expect(screen.queryByLabelText("Context of this sample (suggested)")).toBeNull();
    await pick(screen.getAllByLabelText("Context of this sample")[1], "Text messages");
    expect(save().disabled).toBe(false);

    fireEvent.click(save());
    await waitFor(() => expect(commands.importWritingSamples).toHaveBeenCalledTimes(2));
    const calls = commands.importWritingSamples.mock.calls.map((c: unknown[]) => [
      (c[1] as { text: string }[]).map((u) => u.text),
      c[2],
      c[3],
    ]);
    expect(calls).toEqual([
      [["Shipped it #buildinpublic"], "user", "social"],
      [["running late, sorry!"], "user", "text_messages"],
    ]);
  });

  it("keeps No label allowed, and sets every chip at once", async () => {
    commands.importWritingSamples.mockResolvedValue({ imported: [{}, {}], skipped: [] });
    renderPanel();
    paste("Un\n===\nDeux #tag", "Add as 2 samples");
    await pick(screen.getByLabelText("Set the context of all samples"), "Professional");
    expect(screen.queryByLabelText("Context of this sample (suggested)")).toBeNull();
    await pick(screen.getAllByLabelText("Context of this sample")[0], "No label");

    await pick(screen.getByLabelText("Who wrote these?"), "Me");
    fireEvent.click(screen.getByRole("button", { name: /Save 2 samples/ }));
    await waitFor(() => expect(commands.importWritingSamples).toHaveBeenCalledTimes(2));
    expect(commands.importWritingSamples.mock.calls.map((c: unknown[]) => c[3])).toEqual([
      null,
      "professional",
    ]);
  });
});
