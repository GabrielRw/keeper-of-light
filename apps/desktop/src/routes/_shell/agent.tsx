import { useQueryClient } from "@tanstack/react-query";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import {
  ArrowUp02Icon,
  BotIcon,
  BubbleChatAddIcon,
  StopIcon,
  Delete02Icon,
} from "@hugeicons/core-free-icons";
import { Icon } from "@/components/icon";
import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";

import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Spinner } from "@/components/ui/spinner";
import { Textarea } from "@/components/ui/textarea";
import {
  AnswerText,
  type CitationTarget,
  type MemoryCitation,
  type NoteCitation,
} from "@/features/agent/answer-text";
import { MemoriesUsed } from "@/features/agent/memories-used";
import { NotesUsed } from "@/features/agent/notes-used";
import { Sources } from "@/features/agent/sources";
import { useVoice, VoicePicker } from "@/features/agent/voice-picker";
import { LABELS } from "@/features/style/labels";
import type { AgentStreamEvent, IpcError, StyleLabelDto } from "@/lib/ipc/bindings";
import {
  type AgentMessage,
  agentKeys,
  askAgent,
  cancelAgent,
  useChatStatus,
  useConversation,
  useConversations,
  useDeleteConversation,
  useWritingProfiles,
} from "@/lib/ipc/queries";

/** `c`: the conversation; `profile` + `style`: answer in that voice (from a style card's "Use"). */
type AgentSearch = { c?: string; profile?: string; style?: StyleLabelDto };

const UUID = /^[0-9a-f-]{36}$/;

export const Route = createFileRoute("/_shell/agent")({
  validateSearch: (search: Record<string, unknown>): AgentSearch => ({
    ...(typeof search.c === "string" && UUID.test(search.c) && { c: search.c }),
    ...(typeof search.profile === "string" &&
      UUID.test(search.profile) &&
      LABELS.includes(search.style as StyleLabelDto) && {
        profile: search.profile,
        style: search.style as StyleLabelDto,
      }),
  }),
  component: Agent,
});

/** An answer being streamed right now. */
type Pending = {
  question: string;
  text: string;
  citations: CitationTarget[];
  memories: MemoryCitation[];
  notes: NoteCitation[];
  phase: "searching" | "answering";
};

function Agent() {
  const { c: conversationId, profile, style } = Route.useSearch();
  const profiles = useWritingProfiles().data ?? [];
  const [voice, setVoice] = useVoice(
    profile && style && LABELS.includes(style) ? { profileId: profile, label: style } : null,
  );
  const navigate = useNavigate();
  const qc = useQueryClient();
  const conversations = useConversations();
  const messages = useConversation(conversationId);
  const chat = useChatStatus();
  const deleteConversation = useDeleteConversation();
  const [draft, setDraft] = useState("");
  const [pending, setPending] = useState<Pending | null>(null);
  const [error, setError] = useState<IpcError | null>(null);
  const endRef = useRef<HTMLDivElement>(null);

  const streamedLength = pending?.text.length ?? 0;
  // biome-ignore lint/correctness/useExhaustiveDependencies: follow the conversation as it grows.
  useEffect(() => {
    endRef.current?.scrollIntoView({ block: "end" });
  }, [messages.data?.length, streamedLength]);

  const send = async () => {
    const question = draft.trim();
    if (!question || pending) return;
    setError(null);
    setDraft("");
    setPending({ question, text: "", citations: [], memories: [], notes: [], phase: "searching" });
    try {
      const answer = await askAgent(conversationId ?? null, question, onEvent, voice);
      if (answer.generation?.stopped) toast("Answer stopped");
    } catch (e) {
      setError(e as IpcError);
      setDraft(question); // give the question back so nothing is lost
    } finally {
      setPending(null);
      qc.invalidateQueries({ queryKey: agentKeys.all });
    }
  };

  function onEvent(event: AgentStreamEvent) {
    if (event.type === "started") {
      setPending(
        (p) =>
          p && {
            ...p,
            phase: "answering",
            citations: event.evidence.map((e) => ({
              number: e.number,
              entryId: e.entryId,
              localDate: e.localDate,
            })),
            memories: event.memories.map((m) => ({ number: m.number, statement: m.memory.statement })),
            notes: event.notes,
          },
      );
      if (!conversationId) navigate({ to: "/agent", search: { c: event.conversationId }, replace: true });
    } else {
      setPending((p) => p && { ...p, text: p.text + event.text });
    }
  }

  return (
    <div className="flex h-full">
      <aside className="flex w-60 shrink-0 flex-col border-r" aria-label="Conversations">
        <div className="p-2">
          <Button
            variant="outline"
            className="w-full justify-start"
            onClick={() => navigate({ to: "/agent", search: {} })}
            disabled={!!pending}
          >
            <Icon icon={BubbleChatAddIcon} /> New conversation
          </Button>
        </div>
        <ScrollArea className="min-h-0 flex-1">
          <ul className="flex flex-col gap-0.5 p-2 pt-0">
            {conversations.data?.map((c) => (
              <li key={c.id} className="group relative">
                <button
                  type="button"
                  onClick={() => navigate({ to: "/agent", search: { c: c.id } })}
                  className={`w-full truncate rounded-md px-2 py-1.5 pr-8 text-left text-sm hover:bg-accent ${
                    c.id === conversationId ? "bg-accent font-medium" : ""
                  }`}
                  aria-current={c.id === conversationId ? "page" : undefined}
                >
                  {c.title}
                </button>
                <Button
                  variant="ghost"
                  size="icon"
                  className="absolute top-1 right-1 size-6 opacity-0 group-hover:opacity-100 focus-visible:opacity-100"
                  aria-label={`Delete conversation ${c.title}`}
                  onClick={() =>
                    deleteConversation.mutate(c.id, {
                      onSuccess: () => {
                        toast.success("Conversation deleted");
                        if (c.id === conversationId) navigate({ to: "/agent", search: {} });
                      },
                    })
                  }
                >
                  <Icon icon={Delete02Icon} />
                </Button>
              </li>
            ))}
          </ul>
        </ScrollArea>
      </aside>

      <section className="flex min-w-0 flex-1 flex-col">
        <ScrollArea className="min-h-0 flex-1">
          <div className="mx-auto flex max-w-3xl flex-col gap-6 px-6 py-6">
            {!conversationId && !pending && <Intro />}
            {messages.data?.map((m) => (
              <Message key={m.id} message={m} />
            ))}
            {pending && <PendingAnswer pending={pending} />}
            {error && (
              <p role="alert" className="text-sm text-destructive">
                {error.message}
              </p>
            )}
            <div ref={endRef} />
          </div>
        </ScrollArea>
        <div className="border-t bg-background">
          <form
            className="mx-auto max-w-3xl px-6 py-4"
            onSubmit={(e) => {
              e.preventDefault();
              send();
            }}
          >
            <div className="rounded-2xl border bg-card p-2 shadow-xs focus-within:ring-2 focus-within:ring-ring/30">
              <Textarea
                value={draft}
                onChange={(e) => setDraft(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
                    e.preventDefault();
                    send();
                  }
                }}
                placeholder="Ask about your journal…"
                aria-label="Question"
                className="min-h-12 resize-none border-0 bg-transparent shadow-none focus-visible:ring-0 dark:bg-transparent"
              />
              <div className="flex items-center gap-2">
                <VoicePicker profiles={profiles} voice={voice} onChange={setVoice} disabled={!!pending} />
                <ChatStatusLine status={chat.data} streaming={!!pending} />
                {pending ? (
                  <Button
                    type="button"
                    size="icon"
                    variant="secondary"
                    className="ml-auto rounded-full"
                    onClick={() => cancelAgent()}
                    aria-label="Stop the answer"
                  >
                    <Icon icon={StopIcon} />
                  </Button>
                ) : (
                  <Button
                    type="submit"
                    size="icon"
                    className="ml-auto rounded-full"
                    disabled={!draft.trim()}
                    aria-label="Ask"
                  >
                    <Icon icon={ArrowUp02Icon} />
                  </Button>
                )}
              </div>
            </div>
          </form>
        </div>
      </section>
    </div>
  );
}

function Intro() {
  return (
    <div className="flex flex-col items-center gap-2 py-16 text-center">
      <Icon icon={BotIcon} className="size-8 text-muted-foreground" aria-hidden />
      <p className="font-medium">Ask anything about your journal</p>
      <p className="max-w-sm text-sm text-muted-foreground">
        "What did I decide about the job offer?" · "Pourquoi je dormais mal en octobre ?" Answers use only
        your entries, run on this Mac, and show which entries they relied on.
      </p>
    </div>
  );
}

function UserBubble({ text }: { text: string }) {
  return (
    <div className="ml-auto max-w-[85%] rounded-2xl bg-primary px-4 py-2 whitespace-pre-wrap text-primary-foreground">
      {text}
    </div>
  );
}

function Message({ message }: { message: AgentMessage }) {
  if (message.role === "user") return <UserBubble text={message.content} />;
  const citations = message.evidence.map((e) => ({
    number: e.number,
    entryId: e.entry.id,
    localDate: e.entry.localDate,
  }));
  return (
    <article className="flex flex-col gap-3" aria-label="Answer">
      <AnswerText
        text={message.content}
        citations={citations}
        memories={message.memories.map((m) => ({ number: m.number, statement: m.memory.statement }))}
        notes={message.notes}
      />
      {message.generation?.stopped && (
        <p className="text-xs text-muted-foreground">Stopped before the end.</p>
      )}
      <Sources evidence={message.evidence} />
      <MemoriesUsed memories={message.memories} />
      <NotesUsed notes={message.notes} />
    </article>
  );
}

function PendingAnswer({ pending }: { pending: Pending }) {
  return (
    <>
      <UserBubble text={pending.question} />
      <article className="flex flex-col gap-3" aria-label="Answer" aria-busy="true">
        {pending.text ? (
          <AnswerText
            text={pending.text}
            citations={pending.citations}
            memories={pending.memories}
            notes={pending.notes}
          />
        ) : (
          <p className="flex items-center gap-2 text-sm text-muted-foreground">
            <Spinner />
            {pending.phase === "searching" ? "Searching your journal…" : "Thinking…"}
          </p>
        )}
      </article>
    </>
  );
}

function ChatStatusLine({
  status,
  streaming,
}: {
  status: ReturnType<typeof useChatStatus>["data"];
  streaming: boolean;
}) {
  if (!status) return null;
  const text =
    status.state === "ready"
      ? streaming
        ? "Answering on this Mac"
        : "Answers run on this Mac"
      : status.state === "not_loaded"
        ? "The model loads on your first question (a few seconds)"
        : `Unavailable: ${status.message}`;
  return (
    <span
      className={`text-xs ${status.state === "unavailable" ? "text-destructive" : "text-muted-foreground"}`}
    >
      {text}
    </span>
  );
}
