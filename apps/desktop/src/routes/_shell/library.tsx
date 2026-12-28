import { createFileRoute } from "@tanstack/react-router";

import { cn } from "cn";

import { Badge } from "@/components/ui/badge";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { ConsolidationCard } from "@/features/memory/consolidation-card";
import { MapView } from "@/features/memory/map/map-view";
import { MemoryList } from "@/features/memory/memory-list";
import { PatternsView } from "@/features/memory/patterns-view";
import { ReviewQueue } from "@/features/memory/review-queue";
import { useMemoryCandidates } from "@/lib/ipc/queries";

type LibraryTab = "review" | "memories" | "patterns" | "map";
type LibrarySearch = { tab?: LibraryTab };

export const Route = createFileRoute("/_shell/library")({
  validateSearch: (search: Record<string, unknown>): LibrarySearch =>
    search.tab === "review" || search.tab === "memories" || search.tab === "patterns" || search.tab === "map"
      ? { tab: search.tab }
      : {},
  component: Library,
});

function Library() {
  const { tab } = Route.useSearch();
  const navigate = Route.useNavigate();
  const waiting = useMemoryCandidates().data?.length ?? 0;
  return (
    // The map needs room for its scales and charts.
    <div className={cn("mx-auto flex flex-col gap-4 p-6", tab === "map" ? "max-w-5xl" : "max-w-3xl")}>
      <ConsolidationCard />
      <Tabs
        value={tab ?? (waiting > 0 ? "review" : "memories")}
        onValueChange={(v) => navigate({ search: { tab: v as LibraryTab }, replace: true })}
      >
        <TabsList>
          <TabsTrigger value="review">
            Review
            {waiting > 0 && (
              <Badge variant="secondary" className="ml-1 h-4 min-w-4 px-1 text-[10px]">
                {waiting}
              </Badge>
            )}
          </TabsTrigger>
          <TabsTrigger value="memories">Memories</TabsTrigger>
          <TabsTrigger value="patterns">Patterns</TabsTrigger>
          <TabsTrigger value="map">Map</TabsTrigger>
        </TabsList>
        <TabsContent value="review" className="mt-2">
          <ReviewQueue />
        </TabsContent>
        <TabsContent value="memories" className="mt-2">
          <MemoryList />
        </TabsContent>
        <TabsContent value="patterns" className="mt-2">
          <PatternsView />
        </TabsContent>
        <TabsContent value="map" className="mt-2">
          <MapView />
        </TabsContent>
      </Tabs>
    </div>
  );
}
