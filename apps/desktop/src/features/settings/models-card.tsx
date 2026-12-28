import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Channel } from "@tauri-apps/api/core";
import {
  Alert02Icon,
  CheckmarkCircle02Icon,
  Delete02Icon,
  Download04Icon,
  PauseIcon,
  PlayIcon,
} from "@hugeicons/core-free-icons";
import { useRef, useState } from "react";
import { toast } from "sonner";

import { Icon } from "@/components/icon";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import { Progress } from "@/components/ui/progress";
import { commands, type DownloadProgressDto, type ModelDto } from "@/lib/ipc/bindings";
import { agentKeys, dictationKeys, journalKeys, modelKeys, toIpcError } from "@/lib/ipc/queries";

const gb = (bytes: number) => `${(bytes / 1e9).toFixed(bytes < 1e9 ? 2 : 1)} GB`;
/** Memory as Apple sells it (binary GB): 24 GB, not 25.8 GB. */
const ram = (bytes: number) => `${Math.round(bytes / 2 ** 30)} GB`;

/** Local models in a Settings card. */
export function ModelsCard() {
  return (
    <Card>
      <CardHeader>
        <CardTitle>Models</CardTitle>
        <CardDescription>
          They run on this Mac. Downloading is the only time the app goes online, and only when you click
          Download. Each file is checked against its published fingerprint before use. Qwen3.5 4B answers by
          default. Qwen3.5 9B answers better but is about half as fast; Ministral 3 8B is there if you prefer
          a model by Mistral. Choose which one answers. For dictation, Parakeet v2 is for English and v3 also
          understands French.
        </CardDescription>
      </CardHeader>
      <CardContent>
        <ModelsList />
      </CardContent>
    </Card>
  );
}

/**
 * Local models: what they do, their size and licence, explicit downloads
 * (pause, resume, discard), which chat model answers, which speech model dictates, deleting unused files,
 * and a warning when a model needs more than half of this Mac's memory.
 * `defaultsOnly` hides the optional alternatives (first-run welcome).
 */
export function ModelsList({ defaultsOnly = false }: { defaultsOnly?: boolean }) {
  const qc = useQueryClient();
  const models = useQuery({ queryKey: modelKeys.list, queryFn: () => commands.listModels() });
  const memory = useQuery({ queryKey: ["machine-memory"], queryFn: () => commands.machineMemory() });
  const [downloading, setDownloading] = useState<{ id: string; done: number; total: number } | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState<string | null>(null);
  const pausing = useRef(false);

  const refresh = () => {
    qc.invalidateQueries({ queryKey: modelKeys.list });
    qc.invalidateQueries({ queryKey: agentKeys.chatStatus });
    qc.invalidateQueries({ queryKey: dictationKeys.status });
  };

  const run = async (m: ModelDto, action: () => Promise<unknown>, success: string) => {
    setBusy(m.id);
    try {
      await action();
      toast.success(success);
    } catch (e) {
      toast.error(`${m.name}: ${toIpcError(e).message}`);
    } finally {
      setBusy(null);
      refresh();
    }
  };

  const choose = (m: ModelDto) =>
    m.role === "speech"
      ? run(
          m,
          () => commands.setActiveSpeechModel(m.id),
          `${m.name} now writes what you dictate. It loads on your next recording.`,
        )
      : run(
          m,
          () => commands.setActiveChatModel(m.id),
          `${m.name} now answers. It loads on your next question.`,
        );

  const remove = (m: ModelDto) => {
    setConfirmDelete(null);
    return run(m, () => commands.deleteModel(m.id), `${m.name} deleted (${gb(m.sizeBytes)} freed)`);
  };

  const discard = (m: ModelDto) =>
    run(m, () => commands.discardModelDownload(m.id), `Unfinished download of ${m.name} deleted`);

  const install = async (m: ModelDto) => {
    pausing.current = false;
    setDownloading({ id: m.id, done: m.partialBytes ?? 0, total: m.sizeBytes });
    const channel = new Channel<DownloadProgressDto>();
    channel.onmessage = (p) => setDownloading({ id: m.id, done: p.doneBytes, total: p.totalBytes });
    try {
      await commands.installModel(m.id, channel);
      toast.success(`${m.name} installed and verified`);
    } catch (e) {
      if (pausing.current) toast(`${m.name} paused. Resume to continue where it stopped.`);
      else toast.error(`${m.name}: ${toIpcError(e).message}`);
    } finally {
      setDownloading(null);
      qc.invalidateQueries({ queryKey: modelKeys.list });
      qc.invalidateQueries({ queryKey: journalKeys.searchStatus });
      qc.invalidateQueries({ queryKey: agentKeys.chatStatus });
      qc.invalidateQueries({ queryKey: dictationKeys.status });
    }
  };

  const pause = () => {
    pausing.current = true;
    void commands.cancelModelInstall();
  };

  const totalMemory = memory.data?.totalBytes ?? null;
  const inUseGb = (models.data ?? [])
    .filter((m) => m.active && m.state !== "missing")
    .reduce((sum, m) => sum + (m.memoryGb ?? 0), 0);

  return (
    <div className="flex flex-col gap-4">
      {models.data
        ?.filter((m) => !defaultsOnly || m.active)
        .map((m) => {
          const live = downloading?.id === m.id ? downloading : null;
          const installed = m.state !== "missing";
          const paused = !live && m.state === "missing" && m.partialBytes != null;
          const canChoose = m.role !== "embedding" && installed && !m.active;
          return (
            <div key={m.id} className="flex flex-col gap-2" data-testid={`model-${m.id}`}>
              <div className="flex items-start justify-between gap-4">
                <div className="flex min-w-0 flex-col gap-0.5">
                  <div className="flex items-center gap-2">
                    <span className="font-medium">{m.name}</span>
                    {m.state === "verified" && (
                      <Badge variant="secondary" className="gap-1">
                        <Icon icon={CheckmarkCircle02Icon} className="size-3" /> Installed
                      </Badge>
                    )}
                    {m.state === "unverified" && (
                      <Badge variant="outline">Present · checked on first use</Badge>
                    )}
                    {m.active && installed && m.role !== "embedding" && (
                      <Badge data-testid={`model-${m.id}-in-use`}>
                        {m.role === "speech" ? "Dictation" : "Answers"}
                      </Badge>
                    )}
                  </div>
                  <span className="text-sm text-muted-foreground">{m.purpose}</span>
                  <span className="text-xs text-muted-foreground">
                    {gb(m.sizeBytes)} · ~{m.memoryGb} GB of memory while in use · {m.licence}
                  </span>
                  {m.memoryWarning && totalMemory != null && (
                    <span
                      className="mt-1 flex items-start gap-1.5 text-xs text-amber-700 dark:text-amber-400"
                      data-testid={`model-${m.id}-memory-warning`}
                    >
                      <Icon icon={Alert02Icon} className="mt-px size-3.5 shrink-0" aria-hidden />
                      With search, it needs more than half of this Mac's {ram(totalMemory)} of memory. Answers
                      may be slow and other apps may slow down.
                    </span>
                  )}
                </div>
                <div className="flex shrink-0 gap-2">
                  {canChoose && (
                    <Button size="sm" variant="outline" onClick={() => choose(m)} disabled={!!busy}>
                      {m.role === "speech" ? "Use for dictation" : "Use for answers"}
                    </Button>
                  )}
                  {installed &&
                    !m.active &&
                    (confirmDelete === m.id ? (
                      <Button size="sm" variant="destructive" onClick={() => remove(m)} disabled={!!busy}>
                        Delete {gb(m.sizeBytes)}?
                      </Button>
                    ) : (
                      <Button
                        size="sm"
                        variant="ghost"
                        onClick={() => setConfirmDelete(m.id)}
                        disabled={!!busy}
                        aria-label={`Delete ${m.name}`}
                      >
                        <Icon icon={Delete02Icon} />
                      </Button>
                    ))}
                  {live && (
                    <Button variant="outline" size="sm" onClick={pause}>
                      <Icon icon={PauseIcon} /> Pause
                    </Button>
                  )}
                  {paused && (
                    <>
                      <Button
                        size="sm"
                        variant="ghost"
                        onClick={() => discard(m)}
                        disabled={!!busy || !!downloading}
                      >
                        Discard
                      </Button>
                      <Button size="sm" onClick={() => install(m)} disabled={!!busy || !!downloading}>
                        <Icon icon={PlayIcon} /> Resume
                      </Button>
                    </>
                  )}
                  {!installed && !live && !paused && (
                    <Button size="sm" onClick={() => install(m)} disabled={!!downloading}>
                      <Icon icon={Download04Icon} /> Download {gb(m.sizeBytes)}
                    </Button>
                  )}
                </div>
              </div>
              {(live || paused) && (
                <div className="flex items-center gap-2">
                  <Progress
                    value={((live?.done ?? m.partialBytes ?? 0) / (live?.total ?? m.sizeBytes)) * 100}
                    className="h-1.5"
                  />
                  <span className="w-44 shrink-0 whitespace-nowrap text-right text-xs text-muted-foreground tabular-nums">
                    {paused && "Paused · "}
                    {gb(live?.done ?? m.partialBytes ?? 0)} / {gb(live?.total ?? m.sizeBytes)}
                  </span>
                </div>
              )}
            </div>
          );
        })}
      {!defaultsOnly && totalMemory != null && (
        <p className="text-xs text-muted-foreground" data-testid="machine-memory">
          This Mac: {ram(totalMemory)} of memory · models in use need ~{inUseGb.toFixed(1)} GB
        </p>
      )}
    </div>
  );
}
