import { Copy01Icon, FolderDownloadIcon, Key01Icon } from "@hugeicons/core-free-icons";
import { Icon } from "@/components/icon";
import { useState } from "react";
import { toast } from "sonner";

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
import { commands, type ExportSummaryDto } from "@/lib/ipc/bindings";
import { toIpcError } from "@/lib/ipc/queries";

/** Export and recovery: the user's ways out, both behind an explanation. */
export function DataCard() {
  const [exportOpen, setExportOpen] = useState(false);
  const [exporting, setExporting] = useState(false);
  const [lastExport, setLastExport] = useState<ExportSummaryDto | null>(null);
  const [recoveryOpen, setRecoveryOpen] = useState(false);
  const [code, setCode] = useState<string | null>(null);

  const runExport = async () => {
    setExporting(true);
    try {
      const summary = await commands.exportLibrary();
      setLastExport(summary);
      setExportOpen(false);
      toast.success(`Exported ${summary.entries} entries and ${summary.conversations} conversations`);
    } catch (e) {
      toast.error(`Export failed: ${toIpcError(e).message}`);
    } finally {
      setExporting(false);
    }
  };

  const reveal = async () => {
    try {
      setCode(await commands.revealRecoveryCode());
    } catch (e) {
      toast.error(toIpcError(e).message);
    }
  };

  return (
    <Card>
      <CardHeader>
        <CardTitle>Your data</CardTitle>
        <CardDescription>
          Take your journal with you, and keep a way back in if this Mac's Keychain is lost.
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        <div className="flex items-start justify-between gap-4">
          <div className="text-sm">
            <p className="font-medium">Export</p>
            <p className="text-muted-foreground">
              Every entry as Markdown and JSON, plus your agent conversations, in a new folder in Downloads.
            </p>
            {lastExport && <p className="mt-1 break-all font-mono text-xs">{lastExport.folder}</p>}
          </div>
          <Button variant="outline" size="sm" onClick={() => setExportOpen(true)}>
            <Icon icon={FolderDownloadIcon} /> Export…
          </Button>
        </div>
        <div className="flex items-start justify-between gap-4">
          <div className="text-sm">
            <p className="font-medium">Recovery code</p>
            <p className="text-muted-foreground">
              Your library is encrypted with a key kept in the Keychain. Write this code down: it is the only
              way to open the library if that key is lost.
            </p>
          </div>
          <Button
            variant="outline"
            size="sm"
            onClick={() => {
              setCode(null);
              setRecoveryOpen(true);
            }}
          >
            <Icon icon={Key01Icon} /> Show…
          </Button>
        </div>
      </CardContent>

      <Dialog open={exportOpen} onOpenChange={setExportOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Export your journal?</DialogTitle>
            <DialogDescription>
              The export is <strong>not encrypted</strong>: anyone who can open the folder can read your
              journal. It is saved in Downloads, readable only by your macOS account. Delete it when you no
              longer need it.
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <DialogClose asChild>
              <Button variant="outline">Cancel</Button>
            </DialogClose>
            <Button onClick={runExport} disabled={exporting}>
              Export to Downloads
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>

      <Dialog open={recoveryOpen} onOpenChange={setRecoveryOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>Recovery code</DialogTitle>
            <DialogDescription>
              Anyone with this code and your library file can read your journal. Write it on paper or store it
              in a password manager — not next to the library, and not in a note on this Mac.
            </DialogDescription>
          </DialogHeader>
          {code ? (
            <div className="flex flex-col gap-2">
              <code className="rounded-md border bg-muted p-3 text-center font-mono text-sm tracking-wider break-all select-all">
                {code}
              </code>
              <Button
                variant="ghost"
                size="sm"
                className="self-center"
                onClick={() =>
                  navigator.clipboard.writeText(code).then(
                    () => toast("Copied. Clipboard managers may keep a copy."),
                    () => toast.error("Could not copy"),
                  )
                }
              >
                <Icon icon={Copy01Icon} /> Copy
              </Button>
            </div>
          ) : (
            <Button onClick={reveal}>Show the code</Button>
          )}
          <DialogFooter>
            <DialogClose asChild>
              <Button variant={code ? "default" : "outline"}>{code ? "I've saved it" : "Cancel"}</Button>
            </DialogClose>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </Card>
  );
}
