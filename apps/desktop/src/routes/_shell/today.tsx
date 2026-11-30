import { createFileRoute } from "@tanstack/react-router";
import { HardDriveIcon } from "@hugeicons/core-free-icons";
import { Icon } from "@/components/icon";

import { Skeleton } from "@/components/ui/skeleton";
import { JournalView } from "@/features/journal/journal-view";
import type { IpcError } from "@/lib/ipc/bindings";
import { RecoveryForm } from "@/features/settings/recovery-form";
import { useAppInfo, useJournalDay } from "@/lib/ipc/queries";

type TodaySearch = { date?: string; entry?: string };

export const Route = createFileRoute("/_shell/today")({
  validateSearch: (search: Record<string, unknown>): TodaySearch => {
    const date =
      typeof search.date === "string" && /^\d{4}-\d{2}-\d{2}$/.test(search.date) ? search.date : undefined;
    // An entry to scroll to and highlight (e.g. opened from search).
    const entry =
      typeof search.entry === "string" && /^[0-9a-f-]{36}$/.test(search.entry) ? search.entry : undefined;
    return { ...(date && { date }), ...(entry && { entry }) };
  },
  component: Today,
});

/** The journal: one layout for every day (ADR 0008). Questions are a setting. */
function Today() {
  const { date, entry: focusId } = Route.useSearch();
  const day = useJournalDay(date ?? null);

  if (day.isError) return <LibraryProblem error={day.error} />;
  if (day.data) return <JournalView key={day.data.date} day={day.data} focusId={focusId} />;
  return (
    <div className="mx-auto flex max-w-[46rem] flex-col gap-8 px-8 pt-6">
      <EntriesSkeleton />
    </div>
  );
}

function EntriesSkeleton() {
  return (
    <div role="status" className="flex flex-col gap-4" aria-busy="true" aria-label="Loading entries">
      <Skeleton className="h-6 w-2/3" />
      <Skeleton className="h-6 w-1/2" />
    </div>
  );
}

function LibraryProblem({ error }: { error: IpcError }) {
  const locked = useAppInfo().data?.library.state === "locked";
  if (locked) {
    return (
      <div role="alert" className="mx-auto flex max-w-md flex-col items-center gap-3 px-6 py-24 text-center">
        <Icon icon={HardDriveIcon} className="size-8 text-muted-foreground" aria-hidden />
        <p className="font-medium">Your library is locked</p>
        <p className="text-sm text-muted-foreground">
          Its key is missing from this Mac (for example after a Keychain reset). Nothing was deleted. Enter
          the recovery code you saved to unlock it.
        </p>
        <RecoveryForm />
      </div>
    );
  }
  const unavailable = error.kind === "unavailable";
  return (
    <div role="alert" className="mx-auto flex max-w-md flex-col items-center gap-3 px-6 py-24 text-center">
      <Icon icon={HardDriveIcon} className="size-8 text-muted-foreground" aria-hidden />
      <p className="font-medium">{unavailable ? "Your library isn't available" : "Something went wrong"}</p>
      <p className="text-sm text-muted-foreground">{error.message}</p>
      {unavailable && (
        <p className="text-sm text-muted-foreground">
          Nothing was deleted. If your library is on an external drive, connect it and restart the app.
        </p>
      )}
    </div>
  );
}
