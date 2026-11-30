import { useEffect, useRef, useState } from "react";
import { createFileRoute } from "@tanstack/react-router";
import { ArrowUpIcon, LockIcon, MicIcon, PaperclipIcon, SparklesIcon } from "lucide-react";

import avatarYou from "@/assets/avatar-you.svg";
import { journalToday, type JournalMessage, type Scope } from "@/data/placeholder";
import { Avatar, AvatarFallback, AvatarImage } from "@/components/ui/avatar";
import { Badge } from "@/components/ui/badge";
import { Bubble, BubbleContent } from "@/components/ui/bubble";
import { Button } from "@/components/ui/button";
import { ScrollArea } from "@/components/ui/scroll-area";
import { Textarea } from "@/components/ui/textarea";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";

export const Route = createFileRoute("/_shell/today")({ component: Today });

function ScopeBadge({ scope }: { scope: Scope }) {
  return (
    <Badge variant={scope === "Private Only" ? "secondary" : "outline"} className="gap-1 text-[10px]">
      <LockIcon className="size-2.5" />
      {scope}
    </Badge>
  );
}

function Message({ m }: { m: JournalMessage }) {
  const mine = m.author === "you";
  return (
    <div className={`flex gap-3 ${mine ? "flex-row-reverse" : ""}`}>
      <Avatar className="size-8">
        {mine ? <AvatarImage src={avatarYou} alt="You" /> : null}
        <AvatarFallback>{mine ? "Y" : <SparklesIcon className="size-4" />}</AvatarFallback>
      </Avatar>
      <div className={`flex min-w-0 flex-1 flex-col gap-1 ${mine ? "items-end" : "items-start"}`}>
        <Bubble align={mine ? "end" : "start"} variant={mine ? "default" : "muted"}>
          <BubbleContent>{m.text}</BubbleContent>
        </Bubble>
        <div className="flex items-center gap-2 text-xs text-muted-foreground">
          <span>{m.time}</span>
          <ScopeBadge scope={m.scope} />
        </div>
      </div>
    </div>
  );
}

function Today() {
  const [messages, setMessages] = useState(journalToday);
  const [draft, setDraft] = useState("");
  const endRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    // Braces matter: newer WebKit/Chromium return a Promise from scrollIntoView,
    // and React would treat a returned value as the effect's cleanup function.
    endRef.current?.scrollIntoView({ block: "end" });
  }, [messages]);

  const send = () => {
    const text = draft.trim();
    if (!text) return;
    const time = new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
    setMessages((ms) => [...ms, { id: crypto.randomUUID(), author: "you", text, time, scope: "Private Only" }]);
    setDraft("");
  };

  return (
    <div className="flex h-full flex-col">
      <ScrollArea className="min-h-0 flex-1">
        <div className="mx-auto flex max-w-3xl flex-col gap-5 px-6 py-6">
          <div className="text-center text-xs text-muted-foreground">
            {new Date().toLocaleDateString([], { weekday: "long", day: "numeric", month: "long" })}
          </div>
          {messages.map((m) => (
            <Message key={m.id} m={m} />
          ))}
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
                if (e.key === "Enter" && !e.shiftKey) {
                  e.preventDefault();
                  send();
                }
              }}
              placeholder="Write about your day…"
              className="min-h-16 resize-none border-0 bg-transparent shadow-none focus-visible:ring-0 dark:bg-transparent"
            />
            <div className="flex items-center gap-1">
              <Button type="button" variant="ghost" size="icon" aria-label="Attach">
                <PaperclipIcon />
              </Button>
              <Tooltip>
                <TooltipTrigger asChild>
                  <span>
                    <Button type="button" variant="ghost" size="icon" aria-label="Voice" disabled>
                      <MicIcon />
                    </Button>
                  </span>
                </TooltipTrigger>
                <TooltipContent>Voice arrives with local Whisper</TooltipContent>
              </Tooltip>
              <ScopeBadge scope="Private Only" />
              <Button type="submit" size="icon" className="ml-auto rounded-full" disabled={!draft.trim()} aria-label="Send">
                <ArrowUpIcon />
              </Button>
            </div>
          </div>
        </form>
      </div>
    </div>
  );
}
