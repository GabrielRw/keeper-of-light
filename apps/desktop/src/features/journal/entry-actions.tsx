import { MoreHorizontalIcon, ViewIcon, Delete02Icon } from "@hugeicons/core-free-icons";
import { Icon } from "@/components/icon";
import { useState } from "react";
import { toast } from "sonner";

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
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import type { JournalEntryDto, PrivacyScopeDto } from "@/lib/ipc/bindings";
import { useChangeEntryScope, useForgetJournalEntry } from "@/lib/ipc/queries";
import { scopeHelp, scopeLabel } from "./scope";

const SCOPES: PrivacyScopeDto[] = [
  "private_only",
  "personal_agent",
  "professional",
  "public_content_approved",
];

/** Per-entry menu: change who may use it, or erase it for good. */
export function EntryActions({ entry }: { entry: JournalEntryDto }) {
  const [confirmOpen, setConfirmOpen] = useState(false);
  const changeScope = useChangeEntryScope();
  const forget = useForgetJournalEntry();

  return (
    <>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <Button
            variant="ghost"
            size="icon"
            className="size-6 opacity-0 transition-opacity group-hover:opacity-100 focus-visible:opacity-100 data-[state=open]:opacity-100"
            aria-label="Entry actions"
          >
            <Icon icon={MoreHorizontalIcon} />
          </Button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" className="w-56">
          <DropdownMenuSub>
            <DropdownMenuSubTrigger>
              <Icon icon={ViewIcon} />
              Visibility
            </DropdownMenuSubTrigger>
            <DropdownMenuSubContent className="w-72">
              <DropdownMenuLabel className="text-xs font-normal text-muted-foreground">
                Who may use this entry
              </DropdownMenuLabel>
              <DropdownMenuRadioGroup
                value={entry.scope}
                onValueChange={(value) =>
                  changeScope.mutate(
                    { id: entry.id, scope: value as PrivacyScopeDto },
                    {
                      onSuccess: (e) => toast.success(`Visibility: ${scopeLabel[e.scope]}`),
                      onError: (e) => toast.error(`Not changed: ${e.message}`),
                    },
                  )
                }
              >
                {SCOPES.map((scope) => (
                  <DropdownMenuRadioItem key={scope} value={scope} className="items-start">
                    <div className="flex flex-col gap-0.5">
                      <span>{scopeLabel[scope]}</span>
                      <span className="text-xs text-muted-foreground">{scopeHelp[scope]}</span>
                    </div>
                  </DropdownMenuRadioItem>
                ))}
              </DropdownMenuRadioGroup>
            </DropdownMenuSubContent>
          </DropdownMenuSub>
          <DropdownMenuSeparator />
          <DropdownMenuItem variant="destructive" onSelect={() => setConfirmOpen(true)}>
            <Icon icon={Delete02Icon} />
            Forget…
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>

      <Dialog open={confirmOpen} onOpenChange={setConfirmOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Forget this entry?</DialogTitle>
            <DialogDescription>
              It will be permanently erased from this Mac: the text, its search index and anything derived
              from it. This cannot be undone.
            </DialogDescription>
          </DialogHeader>
          <blockquote className="line-clamp-3 border-l-2 pl-3 text-sm whitespace-pre-wrap text-muted-foreground">
            {entry.text}
          </blockquote>
          {forget.isError && (
            <p role="alert" className="text-sm text-destructive">
              Not erased: {forget.error.message}
            </p>
          )}
          <DialogFooter>
            <DialogClose asChild>
              <Button variant="outline">Keep it</Button>
            </DialogClose>
            <Button
              variant="destructive"
              disabled={forget.isPending}
              onClick={() =>
                forget.mutate(entry.id, {
                  onSuccess: () => {
                    setConfirmOpen(false);
                    toast.success("Entry forgotten");
                  },
                })
              }
            >
              Forget permanently
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  );
}
