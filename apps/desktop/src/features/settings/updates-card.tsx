import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { useCheckUpdate, useInstallUpdate } from "@/lib/ipc/queries";

/**
 * Updates from a folder on this Mac (ADR 0014). Nothing is checked on its
 * own and nothing goes over the network: a check reads the folder, and an
 * install verifies the release signature before replacing the app.
 */
export function UpdatesCard({ version }: { version?: string }) {
  const check = useCheckUpdate();
  const install = useInstallUpdate();
  const found = check.data?.update ?? null;

  return (
    <Card>
      <CardHeader>
        <CardTitle>Updates</CardTitle>
        <CardDescription>
          {version ? `Version ${version}. ` : ""}Updates come from a folder on this Mac, never from the
          internet.
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        <div className="flex flex-wrap items-center gap-2">
          <Button
            size="sm"
            variant="outline"
            disabled={check.isPending || install.isPending}
            onClick={() => check.mutate()}
          >
            {check.isPending ? "Checking…" : "Check for updates"}
          </Button>
          {found && (
            <Button size="sm" disabled={install.isPending} onClick={() => install.mutate()}>
              {install.isPending ? "Installing…" : `Install ${found.version} and restart`}
            </Button>
          )}
        </div>
        {check.isError && <p className="text-sm text-destructive">{check.error.message}</p>}
        {install.isError && <p className="text-sm text-destructive">{install.error.message}</p>}
        {check.data && !found && (
          <p className="text-sm text-muted-foreground">You have the latest version.</p>
        )}
        {found?.notes && <p className="whitespace-pre-line text-sm">{found.notes}</p>}
        {check.data && (
          <p className="break-all text-xs text-muted-foreground">Looked in {check.data.folder}</p>
        )}
      </CardContent>
    </Card>
  );
}
