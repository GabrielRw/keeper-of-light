import { createFileRoute, Link } from "@tanstack/react-router";

import { Icon } from "@/components/icon";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { PLUGINS, setPluginAdded, useAddedPlugins } from "@/features/plugins/catalog";
import { ExternalPluginCards, InstallPluginButton } from "@/features/plugins/external";

export const Route = createFileRoute("/_shell/plugins/")({ component: PluginStore });

/** The plugin store: features kept apart from the core app, added when you want them. */
function PluginStore() {
  const added = useAddedPlugins();

  return (
    <div className="mx-auto flex max-w-3xl flex-col gap-4 p-6">
      <h1 className="text-lg font-semibold">Plugin store</h1>
      {PLUGINS.length === 0 && <p className="text-sm text-muted-foreground">No plugins are available yet.</p>}
      <div className="grid gap-4 sm:grid-cols-2">
        {PLUGINS.map((p) => {
          const isAdded = added.some((a) => a.id === p.id);
          return (
            <Card key={p.id}>
              <CardHeader className="flex flex-row items-start gap-3">
                <div className="flex size-10 shrink-0 items-center justify-center rounded-lg bg-muted">
                  <Icon icon={p.icon} strokeWidth={1.5} className="size-5" />
                </div>
                <div className="flex flex-col gap-1">
                  <CardTitle>{p.name}</CardTitle>
                  <CardDescription>{p.summary}</CardDescription>
                </div>
              </CardHeader>
              <CardContent className="flex flex-col gap-4">
                <ul className="flex list-disc flex-col gap-1 pl-5 text-sm text-muted-foreground">
                  {p.details.map((d) => (
                    <li key={d}>{d}</li>
                  ))}
                </ul>
                <div className="flex gap-2">
                  {isAdded ? (
                    <>
                      <Button asChild size="sm">
                        <Link to={p.to}>Open</Link>
                      </Button>
                      <Button size="sm" variant="ghost" onClick={() => setPluginAdded(p.id, false)}>
                        Remove
                      </Button>
                    </>
                  ) : (
                    <Button size="sm" onClick={() => setPluginAdded(p.id, true)}>
                      Add
                    </Button>
                  )}
                </div>
              </CardContent>
            </Card>
          );
        })}
      </div>
      <div className="mt-4 flex items-center justify-between gap-4">
        <div className="flex flex-col gap-0.5">
          <h2 className="text-base font-semibold">From other authors</h2>
          <p className="text-sm text-muted-foreground">
            Signed plugins that run in a sandbox, with only the permissions you approve.
          </p>
        </div>
        <InstallPluginButton />
      </div>
      <ExternalPluginCards />
    </div>
  );
}
