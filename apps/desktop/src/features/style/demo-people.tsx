import { QuillWrite01Icon, UserGroupIcon } from "@hugeicons/core-free-icons";
import { useState } from "react";
import { toast } from "sonner";

import { Icon } from "@/components/icon";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { Skeleton } from "@/components/ui/skeleton";
import { type DemoPerson, useAddDemoProfiles, useDemoPeople, useRemoveDemoProfiles } from "@/lib/ipc/queries";

import { LABEL_TEXT } from "./labels";
import { styleName } from "./readiness";

/** "Demo" next to a demo profile's name. */
export function DemoBadge() {
  return (
    <Badge variant="outline" className="h-4 px-1 text-[10px] font-normal text-muted-foreground">
      Demo
    </Badge>
  );
}

function styles(p: DemoPerson): string {
  return p.labels.map((l) => styleName(l, LABEL_TEXT[l])).join(", ");
}

/**
 * The bundled demo people (ADR 0012): public-domain writers whose profiles
 * can be added to try the styles before adding your own writing, and removed
 * again. Their samples are read-only and never part of your journal or memory.
 */
export function DemoPeopleDialog({
  open,
  onOpenChange,
  onAdded,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  /** Called with the first demo profile after adding, to show it. */
  onAdded?: (profileId: string) => void;
}) {
  const people = useDemoPeople();
  const add = useAddDemoProfiles();
  const remove = useRemoveDemoProfiles();
  const [confirmRemove, setConfirmRemove] = useState(false);
  const list = people.data ?? [];
  const added = list.filter((p) => p.profileId !== null);
  const allAdded = list.length > 0 && added.length === list.length;

  const onAdd = () =>
    add.mutate(undefined, {
      onSuccess: async (r) => {
        const skipped = r.skippedPeople.length
          ? ` Skipped ${r.skippedPeople.join(", ")}: you already use the name.`
          : "";
        toast.success(
          r.profilesAdded > 0
            ? `Added ${r.profilesAdded} demo ${r.profilesAdded === 1 ? "person" : "people"}.${skipped}`
            : `Demo people are up to date.${skipped}`,
        );
        const fresh = await people.refetch();
        const first = fresh.data?.find((p) => p.profileId !== null)?.profileId;
        if (first) onAdded?.(first);
        onOpenChange(false);
      },
      onError: (e) => toast.error(e.message),
    });

  const onRemove = () =>
    remove.mutate(undefined, {
      onSuccess: (n) => {
        toast.success(`Removed ${n} demo ${n === 1 ? "profile" : "profiles"}`);
        setConfirmRemove(false);
        onOpenChange(false);
      },
      onError: (e) => toast.error(e.message),
    });

  return (
    <Dialog
      open={open}
      onOpenChange={(o) => {
        if (!o) setConfirmRemove(false);
        onOpenChange(o);
      }}
    >
      <DialogContent className="sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>Demo people</DialogTitle>
          <DialogDescription>
            Try the styles with public-domain writers before adding your own writing. Their samples are
            read-only and stay out of your journal and memory. Remove them any time.
          </DialogDescription>
        </DialogHeader>
        {people.isError && <p className="text-sm text-destructive">{people.error.message}</p>}
        {people.isPending && <Skeleton className="h-40 w-full" />}
        <ul className="flex max-h-[55vh] flex-col gap-3 overflow-y-auto">
          {list.map((p) => (
            <li key={p.key} className="flex flex-col gap-1 rounded-md border p-3">
              <div className="flex items-center gap-2">
                <Icon icon={QuillWrite01Icon} className="size-4 text-muted-foreground" />
                <span className="text-sm font-medium">{p.name}</span>
                {p.profileId && <Badge variant="secondary">Added</Badge>}
              </div>
              <p className="text-sm text-muted-foreground">{p.about}</p>
              <p className="text-xs text-muted-foreground">
                {styles(p)} · {p.sampleCount} samples · {p.licence}
              </p>
              <p className="text-xs text-muted-foreground">
                {p.credit}{" "}
                {p.sources.map((s, i) => (
                  <span key={s.url}>
                    {i > 0 && "; "}
                    <span className="select-all break-all" title={s.url}>
                      {s.title}
                    </span>
                  </span>
                ))}
              </p>
            </li>
          ))}
        </ul>
        <DialogFooter className="items-center">
          {confirmRemove ? (
            <>
              <span className="mr-auto text-sm">Remove all demo profiles and their samples?</span>
              <Button variant="ghost" onClick={() => setConfirmRemove(false)}>
                Cancel
              </Button>
              <Button variant="destructive" disabled={remove.isPending} onClick={onRemove}>
                Remove
              </Button>
            </>
          ) : (
            <>
              {added.length > 0 && (
                <Button variant="ghost" className="mr-auto" onClick={() => setConfirmRemove(true)}>
                  Remove demo people
                </Button>
              )}
              <DialogClose asChild>
                <Button variant="outline">Close</Button>
              </DialogClose>
              {!allAdded && (
                <Button disabled={add.isPending || list.length === 0} onClick={onAdd}>
                  {add.isPending ? "Adding…" : "Add demo people"}
                </Button>
              )}
            </>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/** Shown on a demo profile: who it is, the credit, and that it is read-only. */
export function DemoProfileNote({ demoKey, onManage }: { demoKey: string; onManage: () => void }) {
  const person = useDemoPeople().data?.find((p) => p.key === demoKey);
  return (
    <div className="flex items-start gap-3 rounded-md border border-dashed p-3 text-sm">
      <Icon icon={UserGroupIcon} className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
      <div className="flex min-w-0 flex-col gap-1">
        <p>
          <span className="font-medium">Demo profile.</span>{" "}
          <span className="text-muted-foreground">
            {person?.about ?? "Bundled public-domain writing."} Read-only: add your own profile to use your
            writing.
          </span>
        </p>
        {person && (
          <p className="text-xs text-muted-foreground">
            {person.credit} {person.licence}.
          </p>
        )}
      </div>
      <Button size="sm" variant="ghost" className="ml-auto shrink-0" onClick={onManage}>
        Manage
      </Button>
    </div>
  );
}

/** A nudge for a new owner: no writing yet and no demo people added. */
export function DemoHint({ onOpen }: { onOpen: () => void }) {
  return (
    <div className="flex items-center gap-3 rounded-md border border-dashed p-3 text-sm">
      <Icon icon={UserGroupIcon} className="size-4 shrink-0 text-muted-foreground" />
      <p className="text-muted-foreground">
        No writing yet? Try the styles with demo people: public-domain writers, bundled with the app.
      </p>
      <Button size="sm" variant="secondary" className="ml-auto shrink-0" onClick={onOpen}>
        Try demo people
      </Button>
    </div>
  );
}
