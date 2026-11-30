# ADR 0015: Web search plugin

- **Status:** Proposed
- **Date:** 2026-11-25
- **Decision owners:** Product and engineering
- **Related:** [Privacy §4, §9, §10](../PRIVACY_AND_SECURITY.md), BYO providers plan (PR #30), research notes below

## Context

The owner wants the agent to search online. This ADR covers search only.

What we found (2026-11-25):

- **Search backends for agents are common.** Most use [SearXNG](https://github.com/ihor-sokoliuk/mcp-searxng), a self-hosted metasearch engine: no API key, but it needs a server (usually Docker), covers less than commercial engines, and is AGPL. Commercial search APIs need a key and send the query to that company.
- **Browser drivers exist** ([Playwright MCP](https://playwright.dev/mcp/introduction), Browser Use). Playwright MCP reads pages as an accessibility tree, so no vision model is needed. But each step sends a fresh snapshot, and on a busy page that snapshot is large. Our agent runs Qwen3.5-4B with an 8k context, so it cannot hold more than a few steps. Search does not need a browser: a search API and plain page text are enough.
- **Prompt injection is the main risk.** Hidden instructions in pages have hijacked every major AI browser tested, and vendors say it cannot be fully fixed. Our agent holds the owner's journal and memories, so the danger is not only a wrong answer but a page making the agent **send private text out**, for example inside a search query or a URL.
- **A small tool-calling model** appeared on 2026-11-11: [BotPsy-0.8B](https://huggingface.co/qvac/BotPsy-0.8B) (Tether, Apache 2.0, built on Qwen3.5-0.8B, GGUF 0.8 GB at Q8_0). It is reported to double its base model's tool-calling score (BFCL v4 44.0 vs 23.4). These are the makers' numbers. Its card says it is meant to call tools for facts, not to know or write. See "Model" below.
- Today the agent has no tools at all: it answers from retrieved journal text (ADR 0010, `QueryPersonalAgent`).

## Decision

### 1. A plugin, off by default

Web search is a plugin from the plugin store, labeled **Uses the internet**. Without it the app makes no search requests, and every journal feature works offline as before (Product spec, Story F).

### 2. The owner approves every query

1. In My Agent, the owner asks a question and turns on **Search the web** for that question (a toggle by the send button; it does not stay on).
2. The model proposes one to three search queries **in plain text**. No tool-calling format is needed for this.
3. The app shows the queries, editable, with the provider's name: "These will be sent to SearXNG at …". Nothing is sent until the owner clicks **Search**. They can edit or remove any query.
4. The app sends the approved queries, then fetches the text of at most 3 results per query.
5. The model answers from the journal evidence and the web text, citing web sources by link.

No query is sent without that click, and there is no "always allow" in this version.

### 3. What may leave the Mac

- **Only the approved query text.** Journal text, memories and the conversation are never sent. The model writes the queries before it sees any web text, so a page cannot choose what is searched next.
- **Only URLs the provider returned.** The app fetches result pages from the provider's list, never a URL the model writes or a link found inside a fetched page. A URL is a way to send data, so the model gets no say in which ones are opened.
- Fetches are plain GET requests with no cookies, a generic User-Agent, a 10-second timeout and a 2 MB limit. Only `http` and `https` are allowed, and never `localhost` or private network addresses.

### 4. Web text is data

- Fetched pages are turned into plain text (no scripts run), cut to fit the prompt, and fenced as untrusted data, like journal text today (Privacy §10).
- In web mode the model has no tools and cannot act. An injected instruction can at most bend the answer, and the answer shows its sources.
- Web text is not stored in the library and never becomes memories or writing samples. The answer is stored in the conversation as today, with its web links marked as web sources.

### 5. Providers

A port, `WebSearch`, with adapters in a new crate, `pai-adapters-web`, using `ureq` with rustls as the other connectors do:

- **SearXNG at a URL the owner gives** (their own server, or one on their network). This is the default suggestion: nothing goes to a search company beyond what SearXNG forwards.
- **A commercial search API with the owner's key** (Brave Search first). The key is stored in the Keychain. The settings say plainly that queries go to that company.

The plugin cannot be turned on until a provider is set. We do not scrape search engines' web pages: it breaks often and their terms forbid it.

### 6. Model

- The current chat model (Qwen3.5-4B) writes the queries and the answer. No new model is needed for this decision.
- **BotPsy-0.8B is not adopted now.** For query proposals in plain text, tool-calling skill adds little. It is worth a test later as the step that picks tools, if the agent gets several (search, mail drafts, calendar), because it is small and runs on the same llama.cpp. It should not write answers or mail: its card says it is not a knowledge model, and it is a fifth the size of our writer. The test: the same tool-choice cases on Qwen3.5-4B and BotPsy-0.8B, measured for correct tool, correct arguments and time.

### 7. Audit

`web.search` (provider kind, number of queries, number of pages fetched) and `web.search.cancelled`. No query text and no URLs, as everywhere in the audit log.

## Consequences

- Search costs the owner some setup: a SearXNG server or a search API key.
- Every web question needs one extra click. That is the price of not sending anything unseen.
- Answers can be wrong or manipulated by the pages they cite. The links let the owner check.
- The agent gains its first "action". Later actions can follow the same pattern: the model proposes, the owner approves, the app does it.

## Open questions for the owner

1. Is per-query approval acceptable, or should a later version allow "send without asking" for questions that use no journal text?
2. SearXNG, a commercial API, or both in the first version?
3. Should a web answer be allowed to propose a memory ("I read that…"), or stay out of memories entirely as decided here?
