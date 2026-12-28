// Third-party plugins (ADR 0018): TanStack Query wrappers around the plugin
// commands. Components use these; they never call `invoke` directly.
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";

import {
  commands,
  type IpcError,
  type PluginManifestDto_Serialize as PluginManifest,
  type PluginPermissionDto,
  type PluginPreviewDto_Serialize as PluginPreview,
} from "./bindings";
import { toIpcError } from "./queries";

export type { PluginManifest, PluginPermissionDto, PluginPreview };

export const pluginKeys = { installed: ["plugins", "installed"] as const };

async function ipc<T>(p: Promise<T>): Promise<T> {
  try {
    return await p;
  } catch (e) {
    throw toIpcError(e);
  }
}

/** Installed third-party plugins, by name. */
export function useInstalledPlugins() {
  return useQuery<PluginManifest[], IpcError>({
    queryKey: pluginKeys.installed,
    queryFn: () => ipc(commands.installedPlugins()),
    staleTime: Infinity,
  });
}

/** Read and verify a picked `.kolplugin` file. Installs nothing. */
export function previewPlugin(contentBase64: string): Promise<PluginPreview> {
  return ipc(commands.previewPlugin(contentBase64));
}

export function useInstallPlugin() {
  const qc = useQueryClient();
  return useMutation<PluginManifest, IpcError, { contentBase64: string; sha256: string }>({
    mutationFn: ({ contentBase64, sha256 }) => ipc(commands.installPlugin(contentBase64, sha256)),
    onSuccess: () => qc.invalidateQueries({ queryKey: pluginKeys.installed }),
  });
}

export function useRemovePlugin() {
  const qc = useQueryClient();
  return useMutation<null, IpcError, string>({
    mutationFn: (id) => ipc(commands.removePlugin(id)),
    onSuccess: () => qc.invalidateQueries({ queryKey: pluginKeys.installed }),
  });
}

/** Relay one host API call from plugin `id`'s page; resolves with the JSON reply. */
export async function pluginCall(id: string, call: unknown): Promise<unknown> {
  try {
    return JSON.parse(await commands.pluginCall(id, JSON.stringify(call)));
  } catch (e) {
    return { error: toIpcError(e).message, code: "failed" };
  }
}

/** Base64 of a file's bytes, for IPC. */
export async function fileToBase64(file: File): Promise<string> {
  const bytes = new Uint8Array(await file.arrayBuffer());
  let binary = "";
  const CHUNK = 0x8000;
  for (let i = 0; i < bytes.length; i += CHUNK) {
    binary += String.fromCharCode(...bytes.subarray(i, i + CHUNK));
  }
  return btoa(binary);
}
