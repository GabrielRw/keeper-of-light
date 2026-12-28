// Where the app keeps its files (ADR 0020): the encrypted library and the
// models, in the app data folder or in folders the owner picks (an external
// drive, for example). Moving copies, verifies, switches, then restarts.
import { Channel } from "@tauri-apps/api/core";
import { Alert02Icon, Folder01Icon, HardDriveIcon } from "@hugeicons/core-free-icons";
import { useEffect, useState } from "react";

import { Icon } from "@/components/icon";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Progress } from "@/components/ui/progress";
import { Tabs, TabsList, TabsTrigger } from "@/components/ui/tabs";
import {
  commands,
  type LocationDto,
  type MoveProgressDto,
  type PlannedFolderDto,
  type StoragePlanDto,
} from "@/lib/ipc/bindings";
import { toIpcError, useAppInfo } from "@/lib/ipc/queries";

const DEFAULT: LocationDto = { kind: "default" };

export const size = (bytes: number) =>
  bytes < 1e6
    ? `${Math.max(1, Math.round(bytes / 1e3))} KB`
    : bytes < 1e9
      ? `${(bytes / 1e6).toFixed(0)} MB`
      : `${(bytes / 1e9).toFixed(1)} GB`;

const label = (l: LocationDto) => (l.kind === "default" ? "App data folder on this Mac" : l.path);

/** Settings → Storage. */
export function StorageCard() {
  const info = useAppInfo();
  const [open, setOpen] = useState(false);
  const data = info.data;
  return (
    <Card>
      <CardHeader>
        <CardTitle>Storage</CardTitle>
        <CardDescription>
          Where your encrypted library (journal, memories, writing samples, recordings) and the models are
          kept.
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-3 text-sm">
        <FolderRow
          title="Library"
          path={data?.dataDir}
          problem={data?.library.state === "unavailable" ? "Not available" : null}
        />
        <FolderRow
          title="Models"
          path={data?.modelsDir}
          problem={data && !data.modelsReachable ? "Not reachable" : null}
        />
        <div>
          <Button variant="outline" size="sm" onClick={() => setOpen(true)} disabled={!data}>
            <Icon icon={HardDriveIcon} /> Change location…
          </Button>
        </div>
      </CardContent>
      <StorageChooser open={open} onOpenChange={setOpen} />
    </Card>
  );
}

function FolderRow({ title, path, problem }: { title: string; path?: string; problem: string | null }) {
  return (
    <div className="flex items-start gap-3">
      <Icon icon={Folder01Icon} className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
      <div className="min-w-0">
        <p className="font-medium">
          {title}
          {problem && <span className="ml-2 font-normal text-destructive">{problem}</span>}
        </p>
        <p className="break-all font-mono text-xs text-muted-foreground">{path ?? "…"}</p>
      </div>
    </div>
  );
}

type Phase =
  | { step: "choose" }
  | { step: "moving"; progress: MoveProgressDto | null }
  | { step: "restarting" };

/**
 * Pick the folders, see what will happen, confirm, watch the copy. The app
 * restarts at the end. `beforeRestart` lets onboarding remember its step.
 */
export function StorageChooser({
  open,
  onOpenChange,
  beforeRestart,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  beforeRestart?: () => void;
}) {
  const [together, setTogether] = useState(true);
  const [data, setData] = useState<LocationDto>(DEFAULT);
  const [models, setModels] = useState<LocationDto>(DEFAULT);
  const [keepOld, setKeepOld] = useState(false);
  const [plan, setPlan] = useState<StoragePlanDto | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [phase, setPhase] = useState<Phase>({ step: "choose" });
  const info = useAppInfo();

  // Start from the folders in use, so opening the chooser proposes nothing.
  const chosenData = info.data?.chosenDataDir ?? null;
  const chosenModels = info.data?.chosenModelsDir ?? null;
  useEffect(() => {
    if (!open) return;
    setData(chosenData ? { kind: "folder", path: chosenData } : DEFAULT);
    setModels(chosenModels ? { kind: "folder", path: chosenModels } : DEFAULT);
    setTogether(!chosenData && !chosenModels);
    setKeepOld(false);
    setPhase({ step: "choose" });
  }, [open, chosenData, chosenModels]);

  const effectiveModels = together ? data : models;

  useEffect(() => {
    if (!open) return;
    let live = true;
    setError(null);
    commands
      .planStorage(data, effectiveModels)
      .then((p) => live && setPlan(p))
      .catch((e) => {
        if (!live) return;
        setPlan(null);
        setError(toIpcError(e).message);
      });
    return () => {
      live = false;
    };
  }, [open, data, effectiveModels]);

  const pick = async (set: (l: LocationDto) => void, title: string) => {
    try {
      const path = await commands.pickFolder(title);
      if (path) set({ kind: "folder", path });
    } catch (e) {
      setError(toIpcError(e).message);
    }
  };

  const changes = plan && (plan.data.action !== "stay" || plan.models.action !== "stay");
  const copies = plan ? (plan.data.action === "copy" ? 1 : 0) + (plan.models.action === "copy" ? 1 : 0) : 0;

  const move = async () => {
    setError(null);
    setPhase({ step: "moving", progress: null });
    const channel = new Channel<MoveProgressDto>();
    channel.onmessage = (progress) => setPhase({ step: "moving", progress });
    try {
      await commands.moveStorage(data, effectiveModels, keepOld, channel);
      setPhase({ step: "restarting" });
      beforeRestart?.();
      await commands.restartApp();
    } catch (e) {
      setPhase({ step: "choose" });
      setError(toIpcError(e).message);
    }
  };

  const busy = phase.step !== "choose";

  return (
    <Dialog open={open} onOpenChange={(o) => !busy && onOpenChange(o)}>
      <DialogContent className="sm:max-w-xl" onInteractOutside={(e) => busy && e.preventDefault()}>
        <DialogHeader>
          <DialogTitle>Where should Keeper of Light AI keep its files?</DialogTitle>
          <DialogDescription>
            Pick a folder or a drive: the app makes its own “{APP_FOLDER}” folder inside it. Your library
            stays encrypted wherever it is.
          </DialogDescription>
        </DialogHeader>

        {phase.step === "choose" && (
          <div className="flex flex-col gap-4 text-sm">
            <Tabs value={together ? "one" : "two"} onValueChange={(v) => setTogether(v === "one")}>
              <TabsList>
                <TabsTrigger value="one">One folder for everything</TabsTrigger>
                <TabsTrigger value="two">Separate folders</TabsTrigger>
              </TabsList>
            </Tabs>
            <LocationRow
              title={together ? "Library and models" : "Library"}
              value={data}
              onPick={() =>
                pick(
                  setData,
                  together ? "Choose a folder for Keeper of Light AI" : "Choose a folder for the library",
                )
              }
              onDefault={() => setData(DEFAULT)}
            />
            {!together && (
              <LocationRow
                title="Models"
                value={models}
                onPick={() => pick(setModels, "Choose a folder for the models")}
                onDefault={() => setModels(DEFAULT)}
              />
            )}

            {plan && (
              <ul className="flex flex-col gap-2 rounded-lg border p-3" aria-label="What will happen">
                <PlanLine what="Library" folder={plan.data} />
                <PlanLine what="Models" folder={plan.models} />
              </ul>
            )}
            {plan && <Warnings plan={plan} />}

            {copies > 0 && (
              <label className="flex items-start gap-2">
                <input
                  type="checkbox"
                  className="mt-0.5"
                  checked={keepOld}
                  onChange={(e) => setKeepOld(e.target.checked)}
                />
                <span>
                  Keep the old copy
                  <span className="block text-muted-foreground">
                    {keepOld
                      ? "The files stay in the old folder too. Delete them yourself when you no longer need them."
                      : "The old copy is deleted after the app has restarted and opened the new one."}
                  </span>
                </span>
              </label>
            )}
            {error && (
              <p role="alert" className="text-destructive">
                {error}
              </p>
            )}
          </div>
        )}

        {phase.step === "moving" && (
          <div className="flex flex-col gap-2 text-sm" aria-live="polite">
            <p className="font-medium">Copying and checking your files…</p>
            <Progress
              value={
                phase.progress && phase.progress.totalBytes > 0
                  ? (phase.progress.doneBytes / phase.progress.totalBytes) * 100
                  : 0
              }
              aria-label="Move progress"
            />
            <p className="text-muted-foreground">
              {phase.progress
                ? `${size(phase.progress.doneBytes / 2)} of ${size(phase.progress.totalBytes / 2)}${phase.progress.file ? ` · ${phase.progress.file}` : ""}`
                : "Preparing…"}
            </p>
            <p className="text-muted-foreground">
              Every file is read back and compared before anything is switched. Nothing is deleted now.
            </p>
          </div>
        )}
        {phase.step === "restarting" && (
          <p className="text-sm" aria-live="polite">
            Done. Restarting from the new folder…
          </p>
        )}

        <DialogFooter>
          {phase.step === "choose" && (
            <>
              <Button variant="outline" onClick={() => onOpenChange(false)}>
                Cancel
              </Button>
              <Button onClick={move} disabled={!changes}>
                {plan?.data.action === "use_existing" && copies === 0
                  ? "Switch and restart"
                  : "Move and restart"}
              </Button>
            </>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

export const APP_FOLDER = "Keeper of Light AI";

function LocationRow({
  title,
  value,
  onPick,
  onDefault,
}: {
  title: string;
  value: LocationDto;
  onPick: () => void;
  onDefault: () => void;
}) {
  return (
    <div className="flex items-center gap-3 rounded-lg border p-3">
      <Icon icon={Folder01Icon} className="size-5 shrink-0" />
      <div className="min-w-0 flex-1">
        <div className="font-medium">{title}</div>
        <div className="break-all text-muted-foreground">{label(value)}</div>
      </div>
      {value.kind === "folder" && (
        <Button variant="ghost" size="sm" onClick={onDefault}>
          Use default
        </Button>
      )}
      <Button variant="outline" size="sm" onClick={onPick}>
        Choose…
      </Button>
    </div>
  );
}

function PlanLine({ what, folder }: { what: string; folder: PlannedFolderDto }) {
  const text =
    folder.action === "stay"
      ? "stays where it is"
      : folder.action === "use_existing"
        ? "switches to the library already in"
        : `copies ${size(folder.bytes)} to`;
  return (
    <li>
      <span className="font-medium">{what}</span> {text}
      {folder.action !== "stay" && <span className="block break-all font-mono text-xs">{folder.target}</span>}
      {folder.action === "stay" && (
        <span className="block break-all font-mono text-xs text-muted-foreground">{folder.current}</span>
      )}
    </li>
  );
}

function Warnings({ plan }: { plan: StoragePlanDto }) {
  const notes: string[] = [];
  if (plan.data.action === "use_existing")
    notes.push(
      "That folder already holds a library. The app will open it instead; your current library is not merged into it and stays where it is.",
    );
  if (plan.data.action !== "stay" && plan.data.external)
    notes.push(
      "The library will be on an external drive. Keep it connected while you use the app. If it isn't, the app shows the library as unavailable and creates nothing new.",
    );
  if (plan.models.action !== "stay" && plan.models.external)
    notes.push(
      "Models on an external drive are read while in use: unplugging the drive then closes the app. The internal disk is safer for models.",
    );
  if (notes.length === 0) return null;
  return (
    <ul className="flex flex-col gap-2">
      {notes.map((n) => (
        <li key={n} className="flex gap-2 text-amber-700 dark:text-amber-400">
          <Icon icon={Alert02Icon} className="mt-0.5 size-4 shrink-0" /> {n}
        </li>
      ))}
    </ul>
  );
}
