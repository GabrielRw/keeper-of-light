import type { AppInfoDto } from "@/lib/ipc/bindings";

export function AppInfoList({ info }: { info: AppInfoDto }) {
  return (
    <dl className="grid grid-cols-[8rem_1fr] gap-y-1 text-sm" data-testid="app-info">
      <dt className="text-muted-foreground">App</dt>
      <dd>
        {info.name} {info.version}
      </dd>
      <dt className="text-muted-foreground">{info.host}</dt>
      <dd>{info.hostVersion}</dd>
      <dt className="text-muted-foreground">Platform</dt>
      <dd>
        {info.os} / {info.arch}
      </dd>
      <dt className="text-muted-foreground">Build</dt>
      <dd>
        {info.devMode ? (
          <span className="text-amber-700 dark:text-amber-400">
            Development: separate dev library, key in a file (not the Keychain)
          </span>
        ) : (
          "Release"
        )}
      </dd>
      <dt className="text-muted-foreground">Library</dt>
      <dd>
        {info.library.state === "ready" ? (
          "Open · encrypted"
        ) : (
          <span className="text-destructive">Unavailable: {info.library.message}</span>
        )}
      </dd>
      <dt className="text-muted-foreground">Library folder</dt>
      <dd className="break-all font-mono text-xs">{info.dataDir}</dd>
      <dt className="text-muted-foreground">Models folder</dt>
      <dd className="break-all font-mono text-xs">{info.modelsDir}</dd>
    </dl>
  );
}
