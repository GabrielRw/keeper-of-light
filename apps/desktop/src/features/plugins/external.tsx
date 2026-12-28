import { PuzzleIcon } from "@hugeicons/core-free-icons";
import { Link, useNavigate } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";

import { Icon } from "@/components/icon";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  fileToBase64,
  type PluginManifest,
  type PluginPreview,
  pluginCall,
  previewPlugin,
  useInstalledPlugins,
  useInstallPlugin,
  useRemovePlugin,
} from "@/lib/ipc/plugins";
import { useTheme } from "@/lib/theme";

/** Icon for plugins made by others (their own icon is not shown yet). */
export const EXTERNAL_PLUGIN_ICON = PuzzleIcon;

/** Largest message a plugin page may send through the bridge. */
const MAX_MESSAGE_CHARS = 1_000_000;

/**
 * A plugin's page (ADR 0018), in a sandboxed frame: its own origin, no access
 * to the app, the network or other plugins. Its only way out is
 * `window.keeper`, whose calls arrive here as messages and are relayed to the
 * app with the plugin id of this frame, never one the message names.
 *
 * The frame keeps its window when it navigates, and a sandboxed page has no
 * origin to check, so after the first page the bridge closes: otherwise a
 * plugin could load another plugin's page under its own id.
 */
export function PluginFrame({ plugin }: { plugin: PluginManifest }) {
  const [opening, setOpening] = useState(0);
  return <OneFrame key={opening} plugin={plugin} onReopen={() => setOpening((n) => n + 1)} />;
}

function OneFrame({ plugin, onReopen }: { plugin: PluginManifest; onReopen: () => void }) {
  const frame = useRef<HTMLIFrameElement>(null);
  const loads = useRef(0);
  const [navigated, setNavigated] = useState(false);
  // The page gets the theme it opens with in its address, so it is drawn right
  // the first time, and later changes as messages. Changing the address would
  // count as leaving the page.
  const { resolvedTheme } = useTheme();
  const [firstTheme] = useState(resolvedTheme);

  useEffect(() => {
    frame.current?.contentWindow?.postMessage({ keeper: 1, theme: resolvedTheme }, "*");
  }, [resolvedTheme]);

  useEffect(() => {
    const onMessage = (event: MessageEvent) => {
      const win = frame.current?.contentWindow;
      if (!win || event.source !== win || loads.current > 1) return;
      const m = event.data as { keeper?: unknown; id?: unknown; call?: unknown } | null;
      if (m?.keeper !== 1 || typeof m.id !== "number" || typeof m.call !== "object") return;
      const reply =
        JSON.stringify(m.call).length > MAX_MESSAGE_CHARS
          ? Promise.resolve({ error: "the call is too large", code: "invalid" })
          : pluginCall(plugin.id, m.call);
      void reply.then((r) => {
        if (loads.current <= 1) win.postMessage({ keeper: 1, id: m.id, reply: r }, "*");
      });
    };
    window.addEventListener("message", onMessage);
    return () => window.removeEventListener("message", onMessage);
  }, [plugin.id]);

  if (!plugin.page) {
    return <p className="text-sm text-muted-foreground">This plugin has no page.</p>;
  }
  if (navigated) {
    return (
      <div className="flex flex-col items-start gap-3 text-sm text-muted-foreground">
        <p>This page left {plugin.name}, so it was closed. Plugin pages stay on one page.</p>
        <Button variant="outline" size="sm" onClick={onReopen}>
          Reopen {plugin.name}
        </Button>
      </div>
    );
  }
  return (
    <iframe
      ref={frame}
      title={plugin.name}
      src={`kolplugin://${plugin.id}/${plugin.page}#theme=${firstTheme}`}
      sandbox="allow-scripts"
      referrerPolicy="no-referrer"
      onLoad={() => {
        loads.current += 1;
        if (loads.current > 1) setNavigated(true);
        // It may have changed while the page was loading.
        else frame.current?.contentWindow?.postMessage({ keeper: 1, theme: resolvedTheme }, "*");
      }}
      className="h-full min-h-[70vh] w-full rounded-lg border-0 bg-background"
    />
  );
}

function PermissionList({ preview }: { preview: PluginPreview }) {
  return (
    <ul className="flex flex-col gap-1.5 text-sm">
      {preview.manifest.permissions.map((p) => (
        <li key={p.code} className="flex items-center gap-2">
          <span className={p.sensitive ? "text-amber-600 dark:text-amber-400" : undefined}>
            {p.description}
          </span>
          {preview.installedVersion && preview.newPermissions.includes(p.code) && (
            <Badge variant="secondary">New</Badge>
          )}
        </li>
      ))}
    </ul>
  );
}

/** Pick a `.kolplugin` file, review what it asks for, install it. */
export function InstallPluginButton() {
  const input = useRef<HTMLInputElement>(null);
  const [picked, setPicked] = useState<{ base64: string; preview: PluginPreview } | null>(null);
  const [reading, setReading] = useState(false);
  const install = useInstallPlugin();
  const navigate = useNavigate();

  const onFile = async (file: File | undefined) => {
    if (!file) return;
    setReading(true);
    try {
      const base64 = await fileToBase64(file);
      setPicked({ base64, preview: await previewPlugin(base64) });
    } catch (e) {
      toast.error((e as { message?: string }).message ?? "This file could not be read.");
    } finally {
      setReading(false);
      if (input.current) input.current.value = "";
    }
  };

  const confirm = () => {
    if (!picked) return;
    install.mutate(
      { contentBase64: picked.base64, sha256: picked.preview.sha256 },
      {
        onSuccess: (m) => {
          setPicked(null);
          toast.success(`${m.name} ${m.version} is installed.`);
          if (m.page) void navigate({ to: "/plugins/x/$id", params: { id: m.id } });
        },
        onError: (e) => toast.error(e.message),
      },
    );
  };

  const m = picked?.preview.manifest;
  return (
    <>
      <input
        ref={input}
        type="file"
        accept=".kolplugin"
        className="hidden"
        onChange={(e) => void onFile(e.target.files?.[0])}
      />
      <Button size="sm" variant="outline" disabled={reading} onClick={() => input.current?.click()}>
        {reading ? "Checking…" : "Install from file…"}
      </Button>
      <Dialog open={!!picked} onOpenChange={(open) => !open && setPicked(null)}>
        <DialogContent>
          {m && picked && (
            <>
              <DialogHeader>
                <DialogTitle>
                  {picked.preview.installedVersion
                    ? `Update ${m.name} to ${m.version}?`
                    : `Install ${m.name} ${m.version}?`}
                </DialogTitle>
                <DialogDescription>
                  {m.author ? `By ${m.author}. ` : ""}
                  {m.description}
                </DialogDescription>
              </DialogHeader>
              <div className="flex flex-col gap-2">
                <p className="text-sm font-medium">It will be able to:</p>
                <PermissionList preview={picked.preview} />
                <p className="text-xs text-muted-foreground">
                  The signature checked out. Plugins made by others run in a sandbox and can only do what is
                  listed here. Package {picked.preview.sha256.slice(0, 12)}…
                </p>
              </div>
              <DialogFooter>
                <DialogClose asChild>
                  <Button variant="ghost">Cancel</Button>
                </DialogClose>
                <Button onClick={confirm} disabled={install.isPending}>
                  {picked.preview.installedVersion ? "Update" : "Install"}
                </Button>
              </DialogFooter>
            </>
          )}
        </DialogContent>
      </Dialog>
    </>
  );
}

/** Installed plugins made by others, for the store. */
export function ExternalPluginCards() {
  const { data: plugins = [] } = useInstalledPlugins();
  const remove = useRemovePlugin();
  if (plugins.length === 0) {
    return (
      <p className="text-sm text-muted-foreground">
        No plugins from other authors yet. Install one from a <code>.kolplugin</code> file.
      </p>
    );
  }
  return (
    <div className="grid gap-4 sm:grid-cols-2">
      {plugins.map((p) => (
        <Card key={p.id}>
          <CardHeader className="flex flex-row items-start gap-3">
            <div className="flex size-10 shrink-0 items-center justify-center rounded-lg bg-muted">
              <Icon icon={EXTERNAL_PLUGIN_ICON} strokeWidth={1.5} className="size-5" />
            </div>
            <div className="flex flex-col gap-1">
              <CardTitle>
                {p.name} <span className="text-xs font-normal text-muted-foreground">{p.version}</span>
              </CardTitle>
              <CardDescription>{p.description || (p.author ? `By ${p.author}` : p.id)}</CardDescription>
            </div>
          </CardHeader>
          <CardContent className="flex flex-col gap-4">
            <ul className="flex list-disc flex-col gap-1 pl-5 text-sm text-muted-foreground">
              {p.permissions.map((perm) => (
                <li key={perm.code}>{perm.description}</li>
              ))}
            </ul>
            {p.permissions.some((perm) => perm.code === "notes.write") && (
              <p className="text-xs text-muted-foreground">
                Removing it also removes its copies of your notes, and the My Agent answers that were given
                them.
              </p>
            )}
            <div className="flex gap-2">
              {p.page && (
                <Button asChild size="sm">
                  <Link to="/plugins/x/$id" params={{ id: p.id }}>
                    Open
                  </Link>
                </Button>
              )}
              <Button
                size="sm"
                variant="ghost"
                disabled={remove.isPending}
                onClick={() =>
                  remove.mutate(p.id, {
                    onSuccess: () => toast.success(`${p.name} and its data were removed.`),
                    onError: (e) => toast.error(e.message),
                  })
                }
              >
                Remove
              </Button>
            </div>
          </CardContent>
        </Card>
      ))}
    </div>
  );
}
