import { createFileRoute, Link } from "@tanstack/react-router";

import { Button } from "@/components/ui/button";
import { PluginFrame } from "@/features/plugins/external";
import { useInstalledPlugins } from "@/lib/ipc/plugins";

export const Route = createFileRoute("/_shell/plugins/x/$id")({ component: ExternalPlugin });

/** The page of a plugin made by someone else (ADR 0018). */
function ExternalPlugin() {
  const { id } = Route.useParams();
  const { data: plugins, isPending } = useInstalledPlugins();
  const plugin = plugins?.find((p) => p.id === id);

  if (isPending) return null;
  if (!plugin) {
    return (
      <div className="mx-auto flex max-w-3xl flex-col items-start gap-3 p-6">
        <p className="text-sm text-muted-foreground">This plugin isn't installed.</p>
        <Button asChild size="sm" variant="ghost">
          <Link to="/plugins">Plugin store</Link>
        </Button>
      </div>
    );
  }
  return (
    <div className="flex h-full flex-col gap-2 p-6">
      <PluginFrame key={`${plugin.id}@${plugin.version}`} plugin={plugin} />
    </div>
  );
}
