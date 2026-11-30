import { createFileRoute } from "@tanstack/react-router";
import { PaletteIcon } from "lucide-react";

import { Placeholder } from "@/components/placeholder";

export const Route = createFileRoute("/_shell/style-studio")({
  component: () => (
    <Placeholder icon={PaletteIcon} title="Style Studio" text="Style profiles learned from your writing will live here." />
  ),
});
