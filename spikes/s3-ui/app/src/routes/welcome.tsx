// Onboarding: the kit's onboarding-screen* / welcome-card* blocks need a licence,
// so this is built from official shadcn primitives (card, progress, button, badge).
import { useEffect, useState } from "react";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { ArrowLeftIcon, ArrowRightIcon, CpuIcon, FolderIcon, HardDriveIcon, LockIcon, ShieldCheckIcon, SparklesIcon, WifiOffIcon } from "lucide-react";

import { ONBOARDED_KEY } from "@/routes/index";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card";
import { Progress } from "@/components/ui/progress";

export const Route = createFileRoute("/welcome")({ component: Welcome });

const steps = ["Welcome", "Privacy", "Data folder", "Model", "First entry"] as const;

function Welcome() {
  const [step, setStep] = useState(0);
  const [download, setDownload] = useState(0);
  const navigate = useNavigate();

  // Simulated model download (placeholder; no network).
  useEffect(() => {
    if (step !== 3 || download >= 100) return;
    const t = setTimeout(() => setDownload((d) => Math.min(100, d + 7)), 120);
    return () => clearTimeout(t);
  }, [step, download]);

  const finish = () => {
    try {
      localStorage.setItem(ONBOARDED_KEY, "1");
    } catch {
      /* ignore */
    }
    navigate({ to: "/today" });
  };

  return (
    <div className="flex min-h-svh items-center justify-center bg-muted/40 p-6">
      <Card className="w-full max-w-lg">
        <CardHeader>
          <div className="mb-2 flex gap-1.5">
            {steps.map((s, i) => (
              <div key={s} className={`h-1 flex-1 rounded-full ${i <= step ? "bg-primary" : "bg-muted"}`} />
            ))}
          </div>
          <Badge variant="secondary" className="w-fit">Step {step + 1} of {steps.length} · {steps[step]}</Badge>
          {step === 0 && (
            <>
              <div className="mt-4 flex size-12 items-center justify-center rounded-xl bg-primary text-primary-foreground">
                <SparklesIcon className="size-6" />
              </div>
              <CardTitle className="text-2xl">Welcome to Personal AI</CardTitle>
              <CardDescription>A journal that remembers, and a model that runs entirely on your Mac.</CardDescription>
            </>
          )}
          {step === 1 && (
            <>
              <CardTitle className="text-2xl">Your data stays here</CardTitle>
              <CardDescription>Three promises, enforced by the app itself.</CardDescription>
            </>
          )}
          {step === 2 && (
            <>
              <CardTitle className="text-2xl">Choose a data folder</CardTitle>
              <CardDescription>Everything is stored encrypted in one place you control.</CardDescription>
            </>
          )}
          {step === 3 && (
            <>
              <CardTitle className="text-2xl">Get the local model</CardTitle>
              <CardDescription>A one-time download. After this, the app works offline.</CardDescription>
            </>
          )}
          {step === 4 && (
            <>
              <CardTitle className="text-2xl">You're ready</CardTitle>
              <CardDescription>Start with one thing that happened today.</CardDescription>
            </>
          )}
        </CardHeader>
        <CardContent className="min-h-32">
          {step === 1 && (
            <ul className="space-y-3 text-sm">
              <li className="flex gap-3"><WifiOffIcon className="size-4 shrink-0" /> No network calls without an explicit action from you.</li>
              <li className="flex gap-3"><LockIcon className="size-4 shrink-0" /> Entries are encrypted at rest; the key lives in your Keychain.</li>
              <li className="flex gap-3"><ShieldCheckIcon className="size-4 shrink-0" /> Every message is <Badge variant="secondary">Private Only</Badge> unless you change it.</li>
            </ul>
          )}
          {step === 2 && (
            <div className="flex items-center gap-3 rounded-lg border p-3 text-sm">
              <FolderIcon className="size-5" />
              <div className="flex-1">
                <div className="font-medium">~/Library/Application Support/Personal AI</div>
                <div className="text-muted-foreground">Default location</div>
              </div>
              <Button variant="outline" size="sm"><HardDriveIcon /> Change…</Button>
            </div>
          )}
          {step === 3 && (
            <div className="space-y-3 text-sm">
              <div className="flex items-center gap-3">
                <CpuIcon className="size-5" />
                <div className="flex-1">
                  <div className="font-medium">Placeholder model · Q4 · 4.1 GB</div>
                  <div className="text-muted-foreground">{download < 100 ? `Downloading… ${download}%` : "Ready"}</div>
                </div>
              </div>
              <Progress value={download} />
            </div>
          )}
          {step === 4 && (
            <p className="rounded-lg border border-dashed p-4 text-sm text-muted-foreground">
              "What made today different from yesterday?"
            </p>
          )}
        </CardContent>
        <CardFooter className="justify-between">
          <Button variant="ghost" disabled={step === 0} onClick={() => setStep((s) => s - 1)}>
            <ArrowLeftIcon /> Back
          </Button>
          {step < steps.length - 1 ? (
            <Button onClick={() => setStep((s) => s + 1)} disabled={step === 3 && download < 100}>
              Continue <ArrowRightIcon />
            </Button>
          ) : (
            <Button onClick={finish}>Open journal <ArrowRightIcon /></Button>
          )}
        </CardFooter>
      </Card>
    </div>
  );
}
