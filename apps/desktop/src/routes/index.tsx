import { createFileRoute, redirect } from "@tanstack/react-router";

export const ONBOARDED_KEY = "personal-ai.onboarded";

export const Route = createFileRoute("/")({
  beforeLoad: () => {
    let onboarded = false;
    try {
      onboarded = localStorage.getItem(ONBOARDED_KEY) === "1";
    } catch {
      /* ignore */
    }
    throw redirect({ to: onboarded ? "/today" : "/welcome" });
  },
});
