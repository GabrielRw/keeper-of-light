import { Add01Icon, UserGroupIcon, UserIcon } from "@hugeicons/core-free-icons";
import { type FormEvent, useState } from "react";
import { toast } from "sonner";

import { Icon } from "@/components/icon";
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
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectSeparator,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { DEFAULT_PROFILE_ID, type WritingProfile, useCreateWritingProfile } from "@/lib/ipc/queries";

import { DemoBadge } from "./demo-people";

const NEW = "__new__";
const DEMOS = "__demos__";
const LAST_KEY = "pai.style.profile";

/** The profile chosen last on this Mac, else "Me". */
export function lastProfileId(): string {
  try {
    return localStorage.getItem(LAST_KEY) ?? DEFAULT_PROFILE_ID;
  } catch {
    return DEFAULT_PROFILE_ID;
  }
}

export function rememberProfile(id: string) {
  try {
    localStorage.setItem(LAST_KEY, id);
  } catch {
    // Storage unavailable: the choice lasts for this visit only.
  }
}

/**
 * Which writing profile's styles are being edited, and a way to create one.
 * A profile is one voice of the owner ("Me", "Work"), with its own samples.
 * Demo profiles (ADR 0012) are listed apart, with a badge.
 */
export function ProfilePicker({
  profiles,
  value,
  onChange,
  onManageDemos,
}: {
  profiles: WritingProfile[];
  value: string;
  onChange: (id: string) => void;
  /** Open the demo people dialog. */
  onManageDemos?: () => void;
}) {
  const [creating, setCreating] = useState(false);
  const own = profiles.filter((p) => !p.demoKey);
  const demos = profiles.filter((p) => p.demoKey);
  return (
    <>
      <Select
        value={value}
        onValueChange={(v) => {
          if (v === NEW) setCreating(true);
          else if (v === DEMOS) onManageDemos?.();
          else onChange(v);
        }}
      >
        <SelectTrigger className="min-w-44" aria-label="Writing profile">
          <Icon icon={UserIcon} strokeWidth={1.5} className="size-4 text-muted-foreground" />
          <SelectValue />
        </SelectTrigger>
        <SelectContent align="end">
          {own.map((p) => (
            <SelectItem key={p.id} value={p.id}>
              {p.name}
            </SelectItem>
          ))}
          {demos.length > 0 && <SelectSeparator />}
          {demos.map((p) => (
            <SelectItem key={p.id} value={p.id}>
              {p.name}
              <DemoBadge />
            </SelectItem>
          ))}
          <SelectSeparator />
          <SelectItem value={NEW}>
            <Icon icon={Add01Icon} strokeWidth={1.5} className="size-4" />
            New profile…
          </SelectItem>
          {onManageDemos && (
            <SelectItem value={DEMOS}>
              <Icon icon={UserGroupIcon} strokeWidth={1.5} className="size-4" />
              Demo people…
            </SelectItem>
          )}
        </SelectContent>
      </Select>
      <NewProfileDialog
        open={creating}
        onOpenChange={setCreating}
        onCreated={(p) => {
          setCreating(false);
          onChange(p.id);
        }}
      />
    </>
  );
}

function NewProfileDialog({
  open,
  onOpenChange,
  onCreated,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onCreated: (profile: WritingProfile) => void;
}) {
  const [name, setName] = useState("");
  const [error, setError] = useState<string | null>(null);
  const create = useCreateWritingProfile();
  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (!name.trim() || create.isPending) return;
    create.mutate(name, {
      onSuccess: (p) => {
        toast.success(`Profile "${p.name}" created`);
        setName("");
        setError(null);
        onCreated(p);
      },
      onError: (err) => setError(err.message),
    });
  };
  return (
    <Dialog
      open={open}
      onOpenChange={(o) => {
        if (!o) {
          setName("");
          setError(null);
        }
        onOpenChange(o);
      }}
    >
      <DialogContent className="sm:max-w-md">
        <form onSubmit={submit} className="flex flex-col gap-4">
          <DialogHeader>
            <DialogTitle>New profile</DialogTitle>
            <DialogDescription>
              A profile is one of your voices, like "Work" or "Side project". It gets its own samples for each
              style. Only writing you wrote counts.
            </DialogDescription>
          </DialogHeader>
          <Input
            autoFocus
            value={name}
            maxLength={60}
            onChange={(e) => {
              setName(e.target.value);
              setError(null);
            }}
            placeholder="Profile name"
            aria-label="Profile name"
            aria-invalid={error ? true : undefined}
          />
          {error && (
            <p role="alert" className="-mt-2 text-sm text-destructive">
              {error}
            </p>
          )}
          <DialogFooter>
            <DialogClose asChild>
              <Button type="button" variant="ghost">
                Cancel
              </Button>
            </DialogClose>
            <Button type="submit" disabled={!name.trim() || create.isPending}>
              {create.isPending ? "Creating…" : "Create profile"}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
