// TanStack Query wrappers around the generated tauri-specta commands (ADR-0005).
// Components use these hooks; they never call `invoke` directly.
import { QueryClient, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback, useEffect, useMemo, useRef } from "react";
import { Channel } from "@tauri-apps/api/core";

import {
  type AssumptionDto,
  commands,
  type CalendarRangeDto_Serialize as CalendarRangeDto,
  type DaySummaryDto,
  type FollowUpDto_Serialize,
  type QuestionVoiceDto,
  type IpcError,
  type JournalDayDto,
  type PersonalityMapDto_Serialize,
  type QuestionnaireItemDto,
  type TraitExampleDto,
  type AgentMessageDto_Serialize,
  type AgentStreamEvent,
  type AgentVoiceDto,
  type WritingProfileDto,
  type ChatStatusDto,
  type DictationDto,
  type DictationStatusDto,
  type ConversationDto,
  type JournalEntryDto,
  type PrivacyScopeDto,
  type SearchResultsDto,
  type SearchStatusDto,
  type CandidateDto_Serialize,
  type ConsolidationStatusDto_Serialize,
  type MemoryDto_Serialize,
  type MemoryPatternsDto,
  type RelationDto,
  type ScopeDto,
  type AuthorshipDto,
  type ImportReportDto_Serialize,
  type LabelFilterDto,
  type SampleCountsDto,
  type SampleUploadDto_Deserialize,
  type StyleLabelDto,
  type WritingSampleDetailDto_Serialize,
  type WritingSampleDto_Serialize,
  type ObservationOverrideDto,
  type StyleExamplesDto_Serialize,
  type StyleProfileDto_Serialize,
  type BlindTrialDto_Serialize,
  type BriefDto_Deserialize,
  type BriefDto_Serialize,
  type BriefSourceDto,
  type ContextResultsDto_Serialize,
  type DraftLanguageDto,
  type JudgmentDto,
  type TestCaseDto_Serialize,
  type DemoPersonDto_Serialize as DemoPersonDto,
  type DemoReportDto,
} from "./bindings";

export const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      // Local data: no network, so no background refetch storms.
      refetchOnWindowFocus: false,
      retry: false,
      staleTime: 30_000,
    },
  },
});

/** Normalise anything thrown by `invoke` into an `IpcError`. */
export function toIpcError(e: unknown): IpcError {
  if (typeof e === "object" && e !== null && "kind" in e && "message" in e) return e as IpcError;
  return { kind: "internal", message: String(e) };
}

export const journalKeys = {
  all: ["journal"] as const,
  search: (query: string) => ["journal", "search", query] as const,
  searchStatus: ["journal", "search-status"] as const,
  day: (date: string | null) => ["journal", "day", date ?? "today"] as const,
  days: ["journal", "days"] as const,
};

export function useAppInfo() {
  return useQuery<Awaited<ReturnType<typeof commands.appInfo>>, IpcError>({
    queryKey: ["app-info"],
    queryFn: () => commands.appInfo().catch((e) => Promise.reject(toIpcError(e))),
  });
}

/** Entries of one day; `null` means today. */
export function useJournalDay(date: string | null) {
  return useQuery<JournalDayDto, IpcError>({
    queryKey: journalKeys.day(date),
    queryFn: () => commands.listJournalDay(date).catch((e) => Promise.reject(toIpcError(e))),
  });
}

export function useJournalDays(limit = 366) {
  return useQuery<DaySummaryDto[], IpcError>({
    queryKey: journalKeys.days,
    queryFn: () => commands.listJournalDays(limit).catch((e) => Promise.reject(toIpcError(e))),
  });
}

export const calendarKeys = {
  all: ["calendar"] as const,
  range: (from: string, to: string) => ["calendar", from, to] as const,
};

/**
 * Everything dated in `from..=to` (read-only). The calendar reflects writes
 * made on every other page, so it refetches whenever it is shown instead of
 * tracking each mutation; neighbouring ranges stay as placeholders meanwhile.
 */
export function useCalendarRange(from: string, to: string) {
  return useQuery<CalendarRangeDto, IpcError>({
    queryKey: calendarKeys.range(from, to),
    queryFn: () => commands.listCalendarRange(from, to).catch((e) => Promise.reject(toIpcError(e))),
    staleTime: 0,
    placeholderData: (previous) => previous,
  });
}

/** Show a just-saved entry in today's list at once, then refresh from storage. */
function savedToday(qc: QueryClient, entry: JournalEntryDto) {
  qc.setQueryData<JournalDayDto>(journalKeys.day(null), (day) =>
    day && !day.entries.some((e) => e.id === entry.id) ? { ...day, entries: [...day.entries, entry] } : day,
  );
  return qc.invalidateQueries({ queryKey: journalKeys.all });
}

export function useCaptureJournalEntry() {
  const qc = useQueryClient();
  return useMutation<JournalEntryDto, IpcError, string>({
    mutationFn: (text) => commands.captureJournalEntry(text).catch((e) => Promise.reject(toIpcError(e))),
    onSuccess: (entry) => savedToday(qc, entry),
  });
}

/** Keyword + meaning search; runs only for queries with at least 2 characters. */
export function useSearch(query: string) {
  const q = query.trim();
  return useQuery<SearchResultsDto, IpcError>({
    queryKey: journalKeys.search(q),
    queryFn: () => commands.searchLibrary(q, 20).catch((e) => Promise.reject(toIpcError(e))),
    enabled: q.length >= 2,
    staleTime: 5_000,
    placeholderData: (previous) => previous,
  });
}

/** Semantic search health; polls while the model loads or indexing runs. */
export function useSearchStatus() {
  return useQuery<SearchStatusDto, IpcError>({
    queryKey: journalKeys.searchStatus,
    queryFn: () => commands.searchStatus(),
    refetchInterval: (q) => {
      const d = q.state.data;
      return d && (d.semantic.state === "loading" || (d.pending ?? 0) > 0) ? 1_500 : false;
    },
  });
}

export function useChangeEntryScope() {
  const qc = useQueryClient();
  return useMutation<JournalEntryDto, IpcError, { id: string; scope: PrivacyScopeDto }>({
    mutationFn: ({ id, scope }) =>
      commands.changeEntryScope(id, scope).catch((e) => Promise.reject(toIpcError(e))),
    onSuccess: () => qc.invalidateQueries({ queryKey: journalKeys.all }),
  });
}

/**
 * Correct an entry's text. The backend replaces it with a new capture (new
 * id, same time, question and scope) and erases what was derived from the old
 * text, so memories and answers are refreshed too.
 */
export function useEditJournalEntry() {
  const qc = useQueryClient();
  return useMutation<JournalEntryDto, IpcError, { id: string; text: string }>({
    mutationFn: ({ id, text }) =>
      commands.editJournalEntry(id, text).catch((e) => Promise.reject(toIpcError(e))),
    onSuccess: (entry, { id }) => {
      // Swap it in place at once, so the bubble doesn't flicker.
      qc.setQueriesData<JournalDayDto>({ queryKey: ["journal", "day"] }, (day) =>
        day ? { ...day, entries: day.entries.map((e) => (e.id === id ? entry : e)) } : day,
      );
      // Memories and agent answers derived from the old text may be gone.
      return qc.invalidateQueries();
    },
  });
}

export function useForgetJournalEntry() {
  const qc = useQueryClient();
  return useMutation<null, IpcError, string>({
    mutationFn: (id) => commands.forgetJournalEntry(id).catch((e) => Promise.reject(toIpcError(e))),
    onSuccess: () => qc.invalidateQueries({ queryKey: journalKeys.all }),
  });
}

// ---------- guided journal (ADR 0008) ----------

/** A question shown in the guided journal (not stored until answered). */
export type ShownQuestion = { text: string; shownAtMs: number };

/** The opening question, or another one skipping `shown` ("+"). Never uses the model. */
export function useGuidedQuestion() {
  return useMutation<string, IpcError, { sessionId: string | null; shown: string[] }>({
    mutationFn: ({ sessionId, shown }) =>
      commands.guidedQuestion(sessionId, shown).catch((e) => Promise.reject(toIpcError(e))),
  });
}

/** Save an answer (and the question it answers) before anything else. */
export function useCaptureGuidedAnswer() {
  const qc = useQueryClient();
  return useMutation<
    JournalEntryDto,
    IpcError,
    { sessionId: string | null; question: ShownQuestion | null; answer: string }
  >({
    mutationFn: ({ sessionId, question, answer }) =>
      commands.captureGuidedAnswer(sessionId, question, answer).catch((e) => Promise.reject(toIpcError(e))),
    onSuccess: (entry) => savedToday(qc, entry),
  });
}

/** The model's reflection and next question about the sitting's latest answer. */
export function useGuidedFollowUp() {
  return useMutation<FollowUpDto_Serialize, IpcError, { sessionId: string; voice: QuestionVoiceDto }>({
    mutationFn: ({ sessionId, voice }) =>
      commands.guidedFollowUp(sessionId, voice).catch((e) => Promise.reject(toIpcError(e))),
  });
}

/** Erase a stored question; the answer stays. */
export function useRemoveGuidedQuestion() {
  const qc = useQueryClient();
  return useMutation<JournalEntryDto, IpcError, string>({
    mutationFn: (id) => commands.removeGuidedQuestion(id).catch((e) => Promise.reject(toIpcError(e))),
    onSuccess: () => qc.invalidateQueries({ queryKey: journalKeys.all }),
  });
}

/**
 * Load the chat model and cache its instructions when the guided journal
 * opens, so the first follow-up does not wait for it. Fire and forget.
 */
export function warmUpGuided(voice: QuestionVoiceDto) {
  commands.guidedWarmUp(voice).catch(() => {});
}

/** The guided journal closed: let memory extraction use the model again. */
export function endGuided() {
  commands.guidedEnd().catch(() => {});
}

/** What a prepared follow-up was prepared for. */
const thinkAheadKey = (
  sessionId: string | null,
  question: string | null,
  draft: string,
  voice: QuestionVoiceDto,
) => JSON.stringify([sessionId, question, draft, voice]);

/**
 * "Async thinking" (ADR 0008): while the user pauses typing, prepare the
 * follow-up for the text as it stands. On Next, `take` returns it if nothing
 * changed since, so the question appears without waiting for the model.
 * Any change cancels the preview in progress; only one runs at a time.
 */
export function useThinkAhead(delayMs = 1200) {
  type Ahead = { key: string; result: Promise<FollowUpDto_Serialize | null> };
  const ahead = useRef<Ahead | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  /** The text a timer is waiting to think about. */
  const scheduled = useRef<string | null>(null);

  const stop = useCallback(() => {
    clearTimeout(timer.current);
    scheduled.current = null;
    if (ahead.current) {
      ahead.current = null;
      commands.cancelGuidedPreview().catch(() => {});
    }
  }, []);

  /** Call whenever the sitting, the question or the draft changes. */
  const update = useCallback(
    (sessionId: string | null, question: string | null, draft: string, voice: QuestionVoiceDto) => {
      const key = thinkAheadKey(sessionId, question, draft, voice);
      if (ahead.current?.key === key || scheduled.current === key) return;
      stop();
      if (!draft.trim()) return;
      scheduled.current = key;
      timer.current = setTimeout(() => {
        scheduled.current = null;
        ahead.current = {
          key,
          result: commands.guidedPreviewFollowUp(sessionId, question, draft, voice).catch(() => null),
        };
      }, delayMs);
    },
    [delayMs, stop],
  );

  /** The prepared follow-up for exactly this text, if there is one. */
  const take = useCallback(
    (sessionId: string | null, question: string | null, draft: string, voice: QuestionVoiceDto) => {
      clearTimeout(timer.current);
      scheduled.current = null;
      const a = ahead.current;
      ahead.current = null;
      return a && a.key === thinkAheadKey(sessionId, question, draft, voice) ? a.result : null;
    },
    [],
  );

  useEffect(() => stop, [stop]);
  return useMemo(() => ({ update, take, stop }), [update, take, stop]);
}

// ---------- agent ----------

export type AgentMessage = AgentMessageDto_Serialize;

export const agentKeys = {
  all: ["agent"] as const,
  conversations: ["agent", "conversations"] as const,
  conversation: (id: string) => ["agent", "conversation", id] as const,
  chatStatus: ["agent", "chat-status"] as const,
};

export function useConversations() {
  return useQuery<ConversationDto[], IpcError>({
    queryKey: agentKeys.conversations,
    queryFn: () => commands.listConversations(200).catch((e) => Promise.reject(toIpcError(e))),
  });
}

export function useConversation(id: string | undefined) {
  return useQuery<AgentMessage[], IpcError>({
    queryKey: agentKeys.conversation(id ?? ""),
    queryFn: () =>
      commands.getConversation(id as string).catch((e) => Promise.reject(toIpcError(e))) as Promise<
        AgentMessage[]
      >,
    enabled: !!id,
  });
}

export function useChatStatus() {
  return useQuery<ChatStatusDto, IpcError>({
    queryKey: agentKeys.chatStatus,
    queryFn: () => commands.chatStatus(),
  });
}

export function useDeleteConversation() {
  const qc = useQueryClient();
  return useMutation<null, IpcError, string>({
    mutationFn: (id) => commands.deleteConversation(id).catch((e) => Promise.reject(toIpcError(e))),
    onSuccess: () => qc.invalidateQueries({ queryKey: agentKeys.all }),
  });
}

/**
 * Ask the agent. `onEvent` receives the evidence first, then text pieces.
 * Resolves with the stored answer; rejects with an `IpcError`.
 */
export async function askAgent(
  conversationId: string | null,
  question: string,
  onEvent: (event: AgentStreamEvent) => void,
  /** Answer in this writing profile's style for one context; `null`: the agent's own voice. */
  voice: AgentVoiceDto | null = null,
): Promise<AgentMessage> {
  const channel = new Channel<AgentStreamEvent>();
  channel.onmessage = onEvent;
  try {
    return (await commands.askAgent(conversationId, question, voice, channel)) as AgentMessage;
  } catch (e) {
    throw toIpcError(e);
  }
}

export const cancelAgent = () => commands.cancelAgent();

// ---------- memories (M4) ----------

export type Memory = MemoryDto_Serialize;
export type MemoryCandidate = CandidateDto_Serialize;
export type ConsolidationStatus = ConsolidationStatusDto_Serialize;

export const memoryKeys = {
  all: ["memories"] as const,
  status: ["memories", "status"] as const,
  candidates: ["memories", "candidates"] as const,
  list: (includeSuperseded: boolean) => ["memories", "list", includeSuperseded] as const,
  patterns: ["memories", "patterns"] as const,
  assumptions: ["memories", "assumptions"] as const,
};

/** Consolidation progress; polls while a run is going. */
export function useConsolidationStatus() {
  const qc = useQueryClient();
  return useQuery<ConsolidationStatus, IpcError>({
    queryKey: memoryKeys.status,
    queryFn: async () => {
      const s = (await commands
        .consolidationStatus()
        .catch((e) => Promise.reject(toIpcError(e)))) as ConsolidationStatus;
      // New proposals may have arrived.
      void qc.invalidateQueries({ queryKey: memoryKeys.candidates });
      return s;
    },
    refetchInterval: (q) => (q.state.data?.running ? 2_000 : false),
  });
}

export function useConsolidateNow() {
  const qc = useQueryClient();
  return useMutation<null, IpcError, void>({
    mutationFn: () => commands.consolidateNow().catch((e) => Promise.reject(toIpcError(e))),
    // The thread picks the signal up immediately; poll from now on.
    onSuccess: () => {
      qc.setQueryData<ConsolidationStatus>(memoryKeys.status, (s) => s && { ...s, running: true });
      setTimeout(() => qc.invalidateQueries({ queryKey: memoryKeys.status }), 500);
    },
  });
}

/** The Map (ADR 0021). Any change to entries refreshes it: examples go with their entry. */
const mapKey = ["journal", "map"] as const;

export function useQuestionnaireItems() {
  return useQuery<QuestionnaireItemDto[], IpcError>({
    queryKey: ["questionnaire", "items"],
    queryFn: () => commands.questionnaireItems().catch((e) => Promise.reject(toIpcError(e))),
    staleTime: Number.POSITIVE_INFINITY,
  });
}

export function usePersonalityMap() {
  return useQuery<PersonalityMapDto_Serialize, IpcError>({
    queryKey: mapKey,
    queryFn: () => commands.personalityMap().catch((e) => Promise.reject(toIpcError(e))),
  });
}

function useMapMutation<T>(run: (input: T) => Promise<unknown>) {
  const qc = useQueryClient();
  return useMutation<unknown, IpcError, T>({
    mutationFn: (input) => run(input).catch((e) => Promise.reject(toIpcError(e))),
    onSuccess: () => qc.invalidateQueries({ queryKey: mapKey }),
  });
}

export const useSaveQuestionnaire = () =>
  useMapMutation((answers: number[]) => commands.saveQuestionnaire(answers));
export const useDeleteQuestionnaire = () => useMapMutation<void>(() => commands.deleteQuestionnaire());
export const useAddTraitExample = () =>
  useMapMutation((example: TraitExampleDto) => commands.addTraitExample(example));
export const useRemoveTraitExample = () =>
  useMapMutation((example: TraitExampleDto) => commands.removeTraitExample(example));

export function useMemoryCandidates() {
  return useQuery<MemoryCandidate[], IpcError>({
    queryKey: memoryKeys.candidates,
    queryFn: () =>
      commands.listMemoryCandidates(200).catch((e) => Promise.reject(toIpcError(e))) as Promise<
        MemoryCandidate[]
      >,
  });
}

export function useMemories(includeSuperseded: boolean) {
  return useQuery<Memory[], IpcError>({
    queryKey: memoryKeys.list(includeSuperseded),
    queryFn: () =>
      commands.listMemories(includeSuperseded, 1000).catch((e) => Promise.reject(toIpcError(e))) as Promise<
        Memory[]
      >,
  });
}

/** The Patterns view: built by rules from approved memories, read-only. */
export function useMemoryPatterns() {
  return useQuery<MemoryPatternsDto, IpcError>({
    queryKey: memoryKeys.patterns,
    queryFn: () => commands.memoryPatterns().catch((e) => Promise.reject(toIpcError(e))),
  });
}

/**
 * What questions took for granted, checked in the background after each
 * answer: refetched whenever the Patterns page opens.
 */
export function usePremiseAssumptions() {
  return useQuery<AssumptionDto[], IpcError>({
    queryKey: memoryKeys.assumptions,
    queryFn: () => commands.premiseAssumptions().catch((e) => Promise.reject(toIpcError(e))),
    refetchOnMount: "always",
  });
}

export function useApproveCandidate() {
  const qc = useQueryClient();
  return useMutation<
    string,
    IpcError,
    { id: string; edited: string | null; relation: RelationDto; scope: ScopeDto | null }
  >({
    mutationFn: ({ id, edited, relation, scope }) =>
      commands
        .approveMemoryCandidate(id, edited, relation, scope)
        .catch((e) => Promise.reject(toIpcError(e))),
    onSuccess: () => qc.invalidateQueries({ queryKey: memoryKeys.all }),
  });
}

export function useRejectCandidate() {
  const qc = useQueryClient();
  return useMutation<null, IpcError, string>({
    mutationFn: (id) => commands.rejectMemoryCandidate(id).catch((e) => Promise.reject(toIpcError(e))),
    onSuccess: () => qc.invalidateQueries({ queryKey: memoryKeys.all }),
  });
}

export function useForgetMemory() {
  const qc = useQueryClient();
  return useMutation<null, IpcError, string>({
    mutationFn: (id) => commands.forgetMemory(id).catch((e) => Promise.reject(toIpcError(e))),
    // Answers that used the memory are erased too.
    onSuccess: () => {
      void qc.invalidateQueries({ queryKey: memoryKeys.all });
      void qc.invalidateQueries({ queryKey: agentKeys.all });
    },
  });
}

/** Keep a memory marked for review, as is or with new wording. */
export function useConfirmMemory() {
  const qc = useQueryClient();
  return useMutation<Memory, IpcError, { id: string; statement?: string }>({
    mutationFn: ({ id, statement }) =>
      commands.confirmMemory(id, statement ?? null).catch((e) => Promise.reject(toIpcError(e))),
    onSuccess: () => qc.invalidateQueries({ queryKey: memoryKeys.all }),
  });
}

// ---------- Style Studio (ADR 0006) ----------

export type WritingSample = WritingSampleDto_Serialize;
export type WritingSampleDetail = WritingSampleDetailDto_Serialize;
export type ImportReport = ImportReportDto_Serialize;
export type SampleUpload = SampleUploadDto_Deserialize;

/** The backend accepts at most this many samples per import call. */
export const IMPORT_BATCH = 100;

export const styleKeys = {
  all: ["style"] as const,
  writingProfiles: ["style", "writing-profiles"] as const,
  counts: (profileId: string) => ["style", "counts", profileId] as const,
  list: (profileId: string, authorship: AuthorshipDto | null, label: LabelFilterDto) =>
    ["style", "list", profileId, authorship, label.type === "is" ? label.label : label.type] as const,
  sample: (id: string) => ["style", "sample", id] as const,
  profiles: (profileId: string) => ["style", "profiles", profileId] as const,
  tests: (label: StyleLabelDto) => ["style", "tests", label] as const,
  trial: (id: string) => ["style", "trial", id] as const,
  results: ["style", "results"] as const,
  demoPeople: ["style", "demo-people"] as const,
};

/** The profile every library starts with ("Me"), as stored by the backend. */
export const DEFAULT_PROFILE_ID = "00000000-0000-4000-8000-000000000001";

export type WritingProfile = WritingProfileDto;

/** The owner's writing profiles, oldest first ("Me" always exists). */
export function useWritingProfiles() {
  return useQuery<WritingProfile[], IpcError>({
    queryKey: styleKeys.writingProfiles,
    queryFn: () => commands.writingProfiles().catch((e) => Promise.reject(toIpcError(e))),
  });
}

export function useCreateWritingProfile() {
  const qc = useQueryClient();
  return useMutation<WritingProfile, IpcError, string>({
    mutationFn: (name) => commands.createWritingProfile(name).catch((e) => Promise.reject(toIpcError(e))),
    onSuccess: () => qc.invalidateQueries({ queryKey: styleKeys.writingProfiles }),
  });
}

export type DemoPerson = DemoPersonDto;

/** The bundled demo people (ADR 0012) and whether each is added. */
export function useDemoPeople() {
  return useQuery<DemoPerson[], IpcError>({
    queryKey: styleKeys.demoPeople,
    queryFn: () => commands.demoPeople().catch((e) => Promise.reject(toIpcError(e))),
  });
}

/** Add every demo person as a read-only profile. Safe to repeat. */
export function useAddDemoProfiles() {
  const qc = useQueryClient();
  return useMutation<DemoReportDto, IpcError, void>({
    mutationFn: () => commands.addDemoProfiles().catch((e) => Promise.reject(toIpcError(e))),
    onSuccess: () => qc.invalidateQueries({ queryKey: styleKeys.all }),
  });
}

/** Permanently remove every demo profile and its samples. */
export function useRemoveDemoProfiles() {
  const qc = useQueryClient();
  return useMutation<number, IpcError, void>({
    mutationFn: () => commands.removeDemoProfiles().catch((e) => Promise.reject(toIpcError(e))),
    onSuccess: () => qc.invalidateQueries({ queryKey: styleKeys.all }),
  });
}

export function useWritingSamples(
  profileId: string,
  authorship: AuthorshipDto | null,
  label: LabelFilterDto,
) {
  return useQuery<WritingSample[], IpcError>({
    queryKey: styleKeys.list(profileId, authorship, label),
    queryFn: () =>
      commands
        .listWritingSamples(profileId, authorship, label, 2000)
        .catch((e) => Promise.reject(toIpcError(e))) as Promise<WritingSample[]>,
    placeholderData: (previous) => previous,
  });
}

export function useSampleCounts(profileId: string) {
  return useQuery<SampleCountsDto, IpcError>({
    queryKey: styleKeys.counts(profileId),
    queryFn: () => commands.writingSampleCounts(profileId).catch((e) => Promise.reject(toIpcError(e))),
  });
}

/** One sample with its full text; `null` disables the query. */
export function useWritingSample(id: string | null) {
  return useQuery<WritingSampleDetail, IpcError>({
    queryKey: styleKeys.sample(id ?? ""),
    queryFn: () =>
      commands
        .getWritingSample(id ?? "")
        .catch((e) => Promise.reject(toIpcError(e))) as Promise<WritingSampleDetail>,
    enabled: id !== null,
  });
}

/**
 * The text of a dropped or picked .txt, .md or .pdf file, for the preview
 * (ADR 0009). PDF text is read in Rust, on this Mac. Saves nothing. A refused
 * file throws an `IpcError` whose message is the reason ("it is empty").
 */
export async function readSampleFile(name: string, contentBase64: string): Promise<string> {
  try {
    return await commands.readSampleFile(name, contentBase64);
  } catch (e) {
    throw toIpcError(e);
  }
}

/** Import in batches of {@link IMPORT_BATCH}; reports progress after each batch. */
/** One sample to import with the context label the owner saw for it (`null`: no label). */
export type LabelledUpload = { upload: SampleUpload; label: StyleLabelDto | null };

/**
 * Import samples, each with its own label. The backend takes one label per
 * call, so samples are sent in groups of the same label (in order of first
 * appearance) and at most `IMPORT_BATCH` per call.
 */
export function useImportWritingSamples() {
  const qc = useQueryClient();
  return useMutation<
    ImportReport,
    IpcError,
    {
      /** The writing profile the samples teach. */
      profileId: string;
      items: LabelledUpload[];
      authorship: AuthorshipDto;
      onProgress?: (done: number) => void;
    }
  >({
    mutationFn: async ({ profileId, items, authorship, onProgress }) => {
      const report: ImportReport = { imported: [], skipped: [] };
      const groups = new Map<StyleLabelDto | null, SampleUpload[]>();
      for (const { upload, label } of items) {
        const group = groups.get(label);
        if (group) group.push(upload);
        else groups.set(label, [upload]);
      }
      let done = 0;
      try {
        for (const [label, uploads] of groups) {
          for (let i = 0; i < uploads.length; i += IMPORT_BATCH) {
            const batch = uploads.slice(i, i + IMPORT_BATCH);
            const r = (await commands.importWritingSamples(
              profileId,
              batch,
              authorship,
              label,
            )) as ImportReport;
            report.imported.push(...r.imported);
            report.skipped.push(...r.skipped);
            done += batch.length;
            onProgress?.(done);
          }
        }
      } catch (e) {
        throw toIpcError(e);
      }
      return report;
    },
    // Earlier batches are saved even if a later one fails.
    onSettled: () => qc.invalidateQueries({ queryKey: styleKeys.all }),
  });
}

export function useSetSampleAuthorship() {
  const qc = useQueryClient();
  return useMutation<WritingSample, IpcError, { id: string; authorship: AuthorshipDto }>({
    mutationFn: ({ id, authorship }) =>
      commands
        .setSampleAuthorship(id, authorship)
        .catch((e) => Promise.reject(toIpcError(e))) as Promise<WritingSample>,
    onSuccess: () => qc.invalidateQueries({ queryKey: styleKeys.all }),
  });
}

export function useSetSampleLabel() {
  const qc = useQueryClient();
  return useMutation<WritingSample, IpcError, { id: string; label: StyleLabelDto | null }>({
    mutationFn: ({ id, label }) =>
      commands
        .setSampleLabel(id, label)
        .catch((e) => Promise.reject(toIpcError(e))) as Promise<WritingSample>,
    onSuccess: () => qc.invalidateQueries({ queryKey: styleKeys.all }),
  });
}

export function useDeleteWritingSample() {
  const qc = useQueryClient();
  return useMutation<null, IpcError, string>({
    mutationFn: (id) => commands.deleteWritingSample(id).catch((e) => Promise.reject(toIpcError(e))),
    onSuccess: () => qc.invalidateQueries({ queryKey: styleKeys.all }),
  });
}

// ---------- Style Studio slice 2: profiles and examples ----------

export type StyleProfile = StyleProfileDto_Serialize;
export type StyleExamples = StyleExamplesDto_Serialize;

/** One writing profile's style per context (readiness of the style cards). */
export function useStyleProfiles(profileId: string) {
  return useQuery<StyleProfile[], IpcError>({
    queryKey: styleKeys.profiles(profileId),
    queryFn: () =>
      commands.styleProfiles(profileId).catch((e) => Promise.reject(toIpcError(e))) as Promise<
        StyleProfile[]
      >,
  });
}

export function useSetObservationOverride() {
  const qc = useQueryClient();
  return useMutation<
    StyleProfile,
    IpcError,
    { label: StyleLabelDto; key: string; value: ObservationOverrideDto | null }
  >({
    mutationFn: ({ label, key, value }) =>
      commands
        .setObservationOverride(label, key, value)
        .catch((e) => Promise.reject(toIpcError(e))) as Promise<StyleProfile>,
    onSuccess: () => qc.invalidateQueries({ queryKey: ["style", "profiles"] }),
  });
}

/** Retrieval only: the owner's samples that would be given as examples. */
export function useFindStyleExamples() {
  return useMutation<
    StyleExamples,
    IpcError,
    { profileId: string; topic: string; label: StyleLabelDto; k: number }
  >({
    mutationFn: ({ profileId, topic, label, k }) =>
      commands
        .findStyleExamples(profileId, topic, label, k)
        .catch((e) => Promise.reject(toIpcError(e))) as Promise<StyleExamples>,
  });
}

// ---------- style drafting and the blind test (ADR 0007) ----------

export type TestCase = TestCaseDto_Serialize;
export type BlindTrial = BlindTrialDto_Serialize;
export type ContextResults = ContextResultsDto_Serialize;
export type Brief = BriefDto_Serialize;

const ipc = <T>(p: Promise<unknown>) => p.catch((e) => Promise.reject(toIpcError(e))) as Promise<T>;

export function useStyleTestCases(label: StyleLabelDto) {
  return useQuery<TestCase[], IpcError>({
    queryKey: styleKeys.tests(label),
    queryFn: () => ipc<TestCase[]>(commands.listStyleTestCases(label)),
  });
}

export function useSetStyleTestCase() {
  const qc = useQueryClient();
  return useMutation<
    null,
    IpcError,
    { sampleId: string; brief: BriefDto_Deserialize; source: BriefSourceDto }
  >({
    mutationFn: ({ sampleId, brief, source }) =>
      ipc<null>(commands.setStyleTestCase(sampleId, brief, source)),
    // Test samples leave retrieval and profiles.
    onSuccess: () => qc.invalidateQueries({ queryKey: styleKeys.all }),
  });
}

export function useRemoveStyleTestCase() {
  const qc = useQueryClient();
  return useMutation<null, IpcError, string>({
    mutationFn: (sampleId) => ipc<null>(commands.removeStyleTestCase(sampleId)),
    onSuccess: () => qc.invalidateQueries({ queryKey: styleKeys.all }),
  });
}

export function useProposeStyleBrief() {
  return useMutation<Brief, IpcError, { sampleId: string; language: DraftLanguageDto | null }>({
    mutationFn: ({ sampleId, language }) => ipc<Brief>(commands.proposeStyleBrief(sampleId, language)),
  });
}

/** Three local generations: takes about a minute on the reference Mac. */
export function useCreateStyleTrial() {
  const qc = useQueryClient();
  return useMutation<string, IpcError, string>({
    mutationFn: (sampleId) => ipc<string>(commands.createStyleTrial(sampleId)),
    onSuccess: () => qc.invalidateQueries({ queryKey: ["style", "tests"] }),
  });
}

export function useBlindTrial(id: string | null) {
  return useQuery<BlindTrial, IpcError>({
    queryKey: styleKeys.trial(id ?? ""),
    queryFn: () => ipc<BlindTrial>(commands.getBlindTrial(id ?? "")),
    enabled: id !== null,
    staleTime: Number.POSITIVE_INFINITY,
  });
}

export function useJudgeStyleTrial() {
  const qc = useQueryClient();
  return useMutation<null, IpcError, { id: string; judgment: JudgmentDto }>({
    mutationFn: ({ id, judgment }) => ipc<null>(commands.judgeStyleTrial(id, judgment)),
    onSuccess: () => qc.invalidateQueries({ queryKey: styleKeys.all }),
  });
}

export function useStyleTestResults() {
  return useQuery<ContextResults[], IpcError>({
    queryKey: styleKeys.results,
    queryFn: () => ipc<ContextResults[]>(commands.styleTestResults()),
  });
}

// ---------- dictation (ADR 0013) ----------

export const dictationKeys = {
  status: ["dictation", "status"] as const,
};

/** Whether the mic button can work (speech model installed, loaded, ...). */
export function useDictationStatus() {
  return useQuery<DictationStatusDto, IpcError>({
    queryKey: dictationKeys.status,
    queryFn: () => commands.dictationStatus(),
    staleTime: 0,
  });
}

export const modelKeys = { list: ["models"] as const };

/** What the speech model in use understands, for the mic's hint. */
export function useDictationLanguages(): string | null {
  const models = useQuery({ queryKey: modelKeys.list, queryFn: () => commands.listModels() });
  return models.data?.find((m) => m.role === "speech" && m.active)?.languages ?? null;
}

/** Start loading the speech model while the person speaks. Best effort. */
export function warmUpDictation() {
  commands.dictationWarmUp().catch(() => {});
}

/** One recording (16 kHz mono PCM16 as base64) → text for the editor. Nothing is stored. */
export function useTranscribeDictation() {
  const qc = useQueryClient();
  return useMutation<DictationDto, IpcError, string>({
    mutationFn: (pcm16Base64) =>
      commands.transcribeDictation(pcm16Base64).catch((e) => Promise.reject(toIpcError(e))),
    onSettled: () => qc.invalidateQueries({ queryKey: dictationKeys.status }),
  });
}

// ---------- updates (ADR 0014) ----------

export type UpdateCheck = Awaited<ReturnType<typeof commands.checkUpdate>>;

/** Reads the updates folder on this Mac; only runs when the owner asks. */
export function useCheckUpdate() {
  return useMutation<UpdateCheck, IpcError, void>({
    mutationFn: () => ipc<UpdateCheck>(commands.checkUpdate()),
  });
}

/** Verifies and installs the waiting update, then the app restarts. */
export function useInstallUpdate() {
  return useMutation<null, IpcError, void>({
    mutationFn: () => ipc<null>(commands.installUpdate()),
  });
}
