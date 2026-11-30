import { useState } from "react";

import { Button } from "@/components/ui/button";
import { Textarea } from "@/components/ui/textarea";
import { commands } from "@/lib/ipc/bindings";
import { toIpcError } from "@/lib/ipc/queries";

/** Unlock a library whose key was lost. The app restarts on success. */
export function RecoveryForm() {
  const [code, setCode] = useState("");
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const unlock = async () => {
    setBusy(true);
    setError(null);
    try {
      await commands.restoreRecoveryCode(code);
    } catch (e) {
      setError(toIpcError(e).message);
      setBusy(false);
    }
  };

  return (
    <form
      className="flex w-full flex-col gap-2 text-left"
      onSubmit={(e) => {
        e.preventDefault();
        unlock();
      }}
    >
      <label htmlFor="recovery-code" className="text-sm font-medium">
        Recovery code
      </label>
      <Textarea
        id="recovery-code"
        value={code}
        onChange={(e) => setCode(e.target.value)}
        placeholder="XXXXX-XXXXX-…"
        className="min-h-16 font-mono"
        autoComplete="off"
        spellCheck={false}
      />
      {error && (
        <p role="alert" className="text-sm text-destructive">
          {error}
        </p>
      )}
      <Button type="submit" disabled={busy || code.trim().length < 20}>
        {busy ? "Unlocking…" : "Unlock library"}
      </Button>
    </form>
  );
}
