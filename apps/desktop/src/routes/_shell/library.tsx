import { createFileRoute } from "@tanstack/react-router";

import { Badge } from "@/components/ui/badge";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { ConsolidationCard } from "@/features/memory/consolidation-card";
import { MemoryList } from "@/features/memory/memory-list";
import { ReviewQueue } from "@/features/memory/review-queue";
import { useMemoryCandidates } from "@/lib/ipc/queries";

type LibraryTab = "review" | "memories";
type LibrarySearch = { tab?: LibraryTab };

export const Route = createFileRoute("/_shell/library")({
  validateSearch: (search: Record<string, unknown>): LibrarySearch =>
    search.tab === "review" || search.tab === "memories" ? { tab: search.tab } : {},
  component: Library,
});

function Library() {
  const { tab } = Route.useSearch();
  const navigate = Route.useNavigate();
  const waiting = useMemoryCandidates().data?.length ?? 0;
  return (
    <div className="mx-auto flex max-w-3xl flex-col gap-4 p-6">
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
        </TabsList>
        <TabsContent value="review" className="mt-2">
          <ReviewQueue />
        </TabsContent>
        <TabsContent value="memories" className="mt-2">
          <MemoryList />
        </TabsContent>
      </Tabs>
    </div>
  );
}
