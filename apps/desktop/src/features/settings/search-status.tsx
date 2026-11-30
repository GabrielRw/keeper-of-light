import type { SearchStatusDto } from "@/lib/ipc/bindings";

export function SearchStatusList({ status }: { status: SearchStatusDto }) {
  const { semantic, indexed, pending } = status;
  return (
    <dl className="grid grid-cols-[8rem_1fr] gap-y-1 text-sm" data-testid="search-status">
      <dt className="text-muted-foreground">Meaning search</dt>
      <dd>
        {semantic.state === "ready" && `Ready · ${semantic.modelId}`}
        {semantic.state === "loading" && "Loading the model…"}
        {semantic.state === "unavailable" && (
          <span className="text-muted-foreground">Unavailable: {semantic.message}</span>
        )}
      </dd>
      {indexed != null && pending != null && (
        <>
          <dt className="text-muted-foreground">Index</dt>
          <dd>
            {indexed} passages indexed
            {pending > 0 && `, ${pending} waiting`}
          </dd>
        </>
      )}
    </dl>
  );
}
