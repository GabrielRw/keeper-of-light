# ADR 0009 — Adding Samples Quickly: Paste, Drop and PDF Text

- **Status:** Accepted (implemented 2026-11-19)
- **Date:** 2026-11-19
- **Decision owners:** Product and engineering
- **Related:** [ADR 0006](0006-style-studio.md) (writing samples, open question 7), [ADR 0001](0001-hexagonal-architecture.md), [ADR 0004](0004-encrypted-local-storage.md), [Privacy §4](../PRIVACY_AND_SECURITY.md)

## Context

The owner wants to load many samples fast: text they copy, and files they already have, PDFs included. The Import dialog (ADR 0006) takes one paste at a time and only `.txt` / `.md`. Every rule of ADR 0006 still holds: the owner states authorship for every batch (no default), samples start Private Only, the audit log holds ids only, nothing leaves the Mac.

## Decision

### 1. Where

The **Samples** tab (where "Edit samples" on a readiness card lands) gets an **Add samples** panel:

- a paste area with **Add as sample** (or **Add as N samples**);
- **Choose files** and drag-and-drop anywhere on the tab, for `.txt`, `.md` and `.pdf`.

Nothing is saved directly. Every paste or file becomes **drafts in a review list**: title and text are editable, any draft can be removed. Then the owner picks **Who wrote these?** (no preselected answer) and the context (preselected from the card they came from), and saves. The existing import (`ImportWritingSamples`) does the saving, so duplicates, limits and audit (`style.import`, ids only) are unchanged.

### 2. One separator: a line with only `===`

A paste or a file is one sample, unless it contains **lines made only of three or more `=`** (spaces around them allowed). Each such line ends one sample and starts the next. The paste area's placeholder and hint say so.

- Not `---`: Markdown uses it for rules and front matter.
- Not blank lines: they separate paragraphs inside one sample.
- `===` can also underline a Markdown heading. For a file that contains `===` lines, the review shows **Keep as one sample** / **Split at === lines**, so a wrong split is one click to undo.
- Pieces of a split file are titled "name (2 of 3)" and keep the file's path and date. Pasted pieces get their title from their first line, as before.

### 3. PDF text: `lopdf` in Rust, behind a port

- **Port** `PdfTextReader` (`pai-application::ports`): bytes in, text out, or `Unreadable` / `Encrypted`.
- **Use case** `ReadSampleFile` (`pai-application::sample_files`): checks the size (20 MB at most, before parsing), the type (`.txt`, `.md`, `.pdf`), emptiness and UTF-8; tidies PDF text (line endings, control characters, trailing spaces, runs of blank lines). A PDF with no letter or digit in its text is reported as **a scan or images of text**: there is no text recognition. It stores and audits nothing.
- **Adapter** `LopdfTextReader` in a new crate `pai-adapters-documents`, using `lopdf` (MIT, pure Rust, default features off). Pages are joined by a blank line. A PDF with an empty user password (copy or print restrictions only) is opened. One that needs a password is refused. Stream decompression is capped at 64 MB, against decompression bombs.
- **IPC:** the UI reads the file the owner dropped or picked and sends its bytes as base64 to `read_sample_file`. Text and Markdown go through the same command, so a non-UTF-8 file is refused clearly instead of being decoded with replacement characters. As in ADR 0006 §5, nothing is written to a temporary file.

**Why Rust and not a JavaScript library (pdf.js):**

| | `lopdf` in Rust | pdf.js in the webview |
| --- | --- | --- |
| Architecture | A port and an adapter, tested with a fake like every other outside dependency. | Parsing logic in the UI, outside the hexagon. |
| CSP | Nothing changes. | Needs a worker (`worker-src 'none'` today) or a main-thread fallback, and a large bundle. |
| Network | No network code in the crate. | Offline in practice, but fonts and CMaps are loaded by URL unless bundled. |
| Text quality | Good for text PDFs (exports, letters, word processors), weaker on exotic font encodings. | Better on unusual fonts. |

The quality gap is acceptable because the owner **sees and edits the text before saving**. If many real PDFs come out badly, `pdf_oxide` or a pdfium adapter can replace the adapter without touching the use case.

### 4. Errors the owner sees

A refused file is listed as "*name* was not added: *reason*", and the other files still go through:

| Case | Reason |
| --- | --- |
| Not `.txt`, `.md` or `.pdf` (or a folder) | only .txt, .md and .pdf files can be imported |
| Empty file, or only whitespace | it is empty |
| Over 20 MB | it is larger than 20 MB |
| Scan or image-only PDF | it has no text to copy: probably a scan or images of text (no text recognition here) |
| Damaged or not really a PDF | it could not be read as a PDF |
| Needs a password | it is protected by a password |
| Text file that is not UTF-8 | it is not plain text |

The size and type checks run in the UI as well, so a 2 GB video dropped by mistake is never read.

### 5. Drag and drop in the window

Tauri's own file-drop handling (`dragDropEnabled`) is turned off for the main window, so the webview receives HTML5 drop events with `File` objects. Nothing else used Tauri's drop events. The UI never sees file paths, only names, as with the file picker.

## Consequences

- One more adapter crate (`pai-adapters-documents`), with a rule in `scripts/check-architecture.mjs`.
- `.pdf` joins `SUPPORTED_EXTENSIONS`: a sample's origin can be a PDF path. The Import dialog still reads `.txt` / `.md` only and ignores PDFs in a folder.
- **Release builds abort on panic** (`panic = "abort"`). `lopdf` returns errors rather than panicking for the damaged files tried, but a parser bug on a hostile PDF would close the app. A crash loses no saved data (nothing is written during extraction). Isolating extraction in a helper process is the fix if this ever happens.
- Base64 adds a third to the IPC payload: 27 MB for the largest PDF accepted.
- Long PDFs can give pieces over 200,000 characters. The review marks them; saving reports them as too long, and the owner can split them with `===`.

## Open questions for the owner

1. Is `===` a good separator for you, or do your files already use something else (for example one post per `---`)?
2. Should OCR for scanned PDFs come later (macOS Vision is local), or is "no text" enough?
3. Should the Import dialog in the header be replaced by this panel, so there is one way to add samples?
