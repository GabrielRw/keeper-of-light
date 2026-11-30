import { createFileRoute } from "@tanstack/react-router";
import { BotIcon } from "lucide-react";

import { Placeholder } from "@/components/placeholder";

export const Route = createFileRoute("/_shell/agent")({
  component: () => (
    <Placeholder icon={BotIcon} title="My Agent" text="Drafts written in your voice, with the evidence they used, will appear here." />
  ),
});
