import { createFileRoute } from "@tanstack/react-router";

import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { AppInfoList } from "@/features/settings/app-info-list";
import { DataCard } from "@/features/settings/data-card";
import { ModelsCard } from "@/features/settings/models-card";
import { SearchStatusList } from "@/features/settings/search-status";
import { StorageCard } from "@/features/settings/storage-card";
import { UpdatesCard } from "@/features/settings/updates-card";
import { useAppInfo, useSearchStatus } from "@/lib/ipc/queries";
import { type Theme, useTheme } from "@/lib/theme";

export const Route = createFileRoute("/_shell/settings")({ component: Settings });

function Settings() {
  const { theme, setTheme } = useTheme();
  const info = useAppInfo();
  const search = useSearchStatus();

  return (
    <div className="mx-auto flex max-w-2xl flex-col gap-4 p-6">
      <Card>
        <CardHeader>
          <CardTitle>Appearance</CardTitle>
          <CardDescription>Stored on this device.</CardDescription>
        </CardHeader>
        <CardContent>
          <Tabs value={theme} onValueChange={(v) => setTheme(v as Theme)}>
            <TabsList>
              <TabsTrigger value="light">Light</TabsTrigger>
              <TabsTrigger value="dark">Dark</TabsTrigger>
              <TabsTrigger value="system">System</TabsTrigger>
            </TabsList>
          </Tabs>
        </CardContent>
      </Card>
      <ModelsCard />
      <Card>
        <CardHeader>
          <CardTitle>Search</CardTitle>
          <CardDescription>
            Keyword search always works. Meaning-based search uses a local model.
          </CardDescription>
        </CardHeader>
        <CardContent>
          {search.data ? (
            <SearchStatusList status={search.data} />
          ) : (
            <p className="text-sm text-muted-foreground">Loading…</p>
          )}
        </CardContent>
      </Card>
      <StorageCard />
      <DataCard />
      <UpdatesCard version={info.data?.version} />
      <Card>
        <CardHeader>
          <CardTitle>About</CardTitle>
          <CardDescription>Everything here is stored on this Mac.</CardDescription>
        </CardHeader>
        <CardContent>
          {info.isError && (
            <p className="text-sm text-destructive">Couldn't load app info: {info.error.message}</p>
          )}
          {info.isPending && <p className="text-sm text-muted-foreground">Loading…</p>}
          {info.data && <AppInfoList info={info.data} />}
        </CardContent>
      </Card>
    </div>
  );
}
