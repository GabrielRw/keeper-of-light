import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";

import { AddSamples } from "@/features/style/add-samples-panel";
import { DemoHint, DemoPeopleDialog, DemoProfileNote } from "@/features/style/demo-people";
import { ImportDialog } from "@/features/style/import-dialog";
import { LABELS } from "@/features/style/labels";
import { lastProfileId, ProfilePicker, rememberProfile } from "@/features/style/profile-picker";
import { ReadinessCards } from "@/features/style/readiness-cards";
import { SampleList } from "@/features/style/sample-list";
import type { StyleLabelDto } from "@/lib/ipc/bindings";
import { DEFAULT_PROFILE_ID, useWritingProfiles } from "@/lib/ipc/queries";

/** `profile`: whose styles are shown; `context`: the style whose samples are open. */
type StyleSearch = { profile?: string; context?: StyleLabelDto };

export const Route = createFileRoute("/_shell/style-studio")({
  validateSearch: (search: Record<string, unknown>): StyleSearch => ({
    ...(typeof search.profile === "string" &&
      /^[0-9a-f-]{36}$/.test(search.profile) && { profile: search.profile }),
    ...(LABELS.includes(search.context as StyleLabelDto) && { context: search.context as StyleLabelDto }),
  }),
  component: StyleStudio,
});

/**
 * Style Studio (ADR 0006): pick a writing profile (one of your voices), then
 * see how ready each of its styles is and add samples to one style at a time.
 */
function StyleStudio() {
  const search = Route.useSearch();
  const navigate = Route.useNavigate();
  const goTo = useNavigate();
  const profiles = useWritingProfiles().data ?? [];
  const wanted = search.profile ?? lastProfileId();
  // A remembered profile that no longer exists falls back to "Me".
  const profileId =
    profiles.length === 0 || profiles.some((p) => p.id === wanted) ? wanted : DEFAULT_PROFILE_ID;
  const profile = profiles.find((p) => p.id === profileId);
  const demoKey = profile?.demoKey ?? null;
  const [demosOpen, setDemosOpen] = useState(false);
  // A new owner: no writing of their own and no demo people yet.
  const showDemoHint = profiles.length > 0 && profiles.every((p) => !p.demoKey && p.sampleCount === 0);
  const samplesRef = useRef<HTMLDivElement>(null);
  const context = search.context && LABELS.includes(search.context) ? search.context : undefined;

  // Bring the opened style's samples into view.
  useEffect(() => {
    if (context) samplesRef.current?.scrollIntoView({ behavior: "smooth", block: "start" });
  }, [context]);

  const setProfile = (id: string) => {
    rememberProfile(id);
    navigate({ search: (s) => ({ ...s, profile: id }), replace: true });
  };

  return (
    <div className="mx-auto flex max-w-3xl flex-col gap-4 p-6">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <h1 className="text-lg font-semibold">Style Studio</h1>
        <div className="flex items-center gap-2">
          {profiles.length > 0 && (
            <ProfilePicker
              profiles={profiles}
              value={profileId}
              onChange={setProfile}
              onManageDemos={() => setDemosOpen(true)}
            />
          )}
          {!demoKey && <ImportDialog profileId={profileId} profileName={profile?.name} />}
        </div>
      </div>
      {demoKey && <DemoProfileNote demoKey={demoKey} onManage={() => setDemosOpen(true)} />}
      {showDemoHint && <DemoHint onOpen={() => setDemosOpen(true)} />}
      <DemoPeopleDialog open={demosOpen} onOpenChange={setDemosOpen} onAdded={setProfile} />
      <ReadinessCards
        key={profileId}
        profileId={profileId}
        readOnly={!!demoKey}
        onEditSamples={(label) =>
          navigate({ search: (s) => ({ ...s, profile: profileId, context: label }), replace: true })
        }
        onUse={(label) => goTo({ to: "/agent", search: { profile: profileId, style: label } })}
      />
      <div ref={samplesRef} className="scroll-mt-4">
        {context && demoKey ? (
          // Demo samples are read-only (ADR 0012): view them, nothing to add.
          <SampleList key={`${profileId}-${context}`} profileId={profileId} fixedLabel={context} readOnly />
        ) : context ? (
          // Paste or drop files anywhere on the panel (ADR 0009); the style is fixed.
          <AddSamples
            key={`${profileId}-${context}`}
            profileId={profileId}
            profileName={profile?.name}
            fixedLabel={context}
            onLeaveStyle={() => navigate({ search: (s) => ({ ...s, context: undefined }), replace: true })}
          >
            <SampleList profileId={profileId} fixedLabel={context} />
          </AddSamples>
        ) : (
          <p className="py-6 text-center text-sm text-muted-foreground">
            {demoKey
              ? "Choose View Samples on a style to read its samples."
              : "Choose Edit Samples on a style to add or review its samples."}
          </p>
        )}
      </div>
    </div>
  );
}
