// Onboarding: the kit's onboarding-screen* / welcome-card* blocks need a licence,
// so this is built from official shadcn primitives (card, progress, button, badge).
import { useState } from "react";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import {
  ArrowLeft02Icon,
  ArrowRight02Icon,
  Folder01Icon,
  SquareLock02Icon,
  SecurityCheckIcon,
  SparklesIcon,
  WifiOff01Icon,
} from "@hugeicons/core-free-icons";
import { Icon } from "@/components/icon";

import { ONBOARDED_KEY } from "@/routes/index";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardDescription, CardFooter, CardHeader, CardTitle } from "@/components/ui/card";
import { ModelsList } from "@/features/settings/models-card";
import { StorageChooser } from "@/features/settings/storage-card";
import { useAppInfo } from "@/lib/ipc/queries";

export const Route = createFileRoute("/welcome")({ component: Welcome });

const steps = ["Welcome", "Privacy", "Data folder", "Model", "First entry"] as const;

/** The step to come back to after the restart that follows a storage move. */
const RESUME_KEY = "personal-ai.welcome-step";

function resumeStep(): number {
  try {
    const saved = Number(localStorage.getItem(RESUME_KEY));
    localStorage.removeItem(RESUME_KEY);
    return Number.isInteger(saved) && saved > 0 && saved < steps.length ? saved : 0;
  } catch {
    return 0;
  }
}

function Welcome() {
  const [step, setStep] = useState(resumeStep);
  const [choosing, setChoosing] = useState(false);
  const navigate = useNavigate();
  const info = useAppInfo();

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
          <Badge variant="secondary" className="w-fit">
            Step {step + 1} of {steps.length} · {steps[step]}
          </Badge>
          {step === 0 && (
            <>
              <div className="mt-4 flex size-12 items-center justify-center rounded-xl bg-primary text-primary-foreground">
                <Icon icon={SparklesIcon} className="size-6" />
              </div>
              <CardTitle className="text-2xl">Welcome to Keeper of Light AI</CardTitle>
              <CardDescription>
                A journal that remembers, and a model that runs entirely on your Mac.
              </CardDescription>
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
              <CardDescription>
                Everything is stored encrypted in one place you control. The app data folder on this Mac is
                the default; you can choose another folder or an external drive.
              </CardDescription>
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
              <li className="flex gap-3">
                <Icon icon={WifiOff01Icon} className="size-4 shrink-0" /> No network calls without an explicit
                action from you.
              </li>
              <li className="flex gap-3">
                <Icon icon={SquareLock02Icon} className="size-4 shrink-0" /> Entries are encrypted at rest;
                the key lives in your Keychain.
              </li>
              <li className="flex gap-3">
                <Icon icon={SecurityCheckIcon} className="size-4 shrink-0" /> Every message is{" "}
                <Badge variant="secondary">Private Only</Badge> unless you change it.
              </li>
            </ul>
          )}
          {step === 2 && (
            <div className="flex flex-col gap-3 text-sm">
              <div className="flex items-center gap-3 rounded-lg border p-3">
                <Icon icon={Folder01Icon} className="size-5 shrink-0" />
                <div className="min-w-0 flex-1">
                  <div className="font-medium break-all">{info.data?.dataDir ?? "…"}</div>
                  <div className="text-muted-foreground">
                    {info.data?.chosenDataDir
                      ? "Your encrypted library lives here."
                      : "Your encrypted library lives here, on this Mac."}
                  </div>
                  <div className="mt-1 break-all text-muted-foreground">
                    Models: {info.data?.modelsDir ?? "…"}
                  </div>
                </div>
              </div>
              <Button
                variant="outline"
                className="self-start"
                onClick={() => setChoosing(true)}
                disabled={!info.data}
              >
                Choose another folder…
              </Button>
              <StorageChooser
                open={choosing}
                onOpenChange={setChoosing}
                beforeRestart={() => {
                  try {
                    localStorage.setItem(RESUME_KEY, "2");
                  } catch {
                    /* ignore: onboarding starts over */
                  }
                }}
              />
            </div>
          )}
          {step === 3 && (
            <div className="space-y-3 text-sm">
              <p className="text-muted-foreground">
                Optional now: journaling and keyword search work without them. You can download them later in
                Settings → Models.
              </p>
              <ModelsList defaultsOnly />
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
            <Icon icon={ArrowLeft02Icon} /> Back
          </Button>
          {step < steps.length - 1 ? (
            <Button onClick={() => setStep((s) => s + 1)}>
              Continue <Icon icon={ArrowRight02Icon} />
            </Button>
          ) : (
            <Button onClick={finish}>
              Open journal <Icon icon={ArrowRight02Icon} />
            </Button>
          )}
        </CardFooter>
      </Card>
    </div>
  );
}
