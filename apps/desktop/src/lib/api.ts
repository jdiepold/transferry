import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export type EntryKind = "file" | "directory" | "symlink" | "other";

export interface DirEntry {
  name: string;
  path: string;
  kind: EntryKind;
  size: number | null;
  /** Unix timestamp in seconds. */
  modified: number | null;
  /** Unix mode bits, e.g. 0o755. */
  permissions: number | null;
}

export interface Crumb {
  name: string;
  path: string;
}

export interface LocalDirectory {
  path: string;
  crumbs: Crumb[];
  entries: DirEntry[];
}

export interface ConnectRequest {
  host: string;
  port: number;
  username: string;
  password: string;
  /** Set after the user confirmed an unknown host key. */
  trustedFingerprint?: string;
  /** Set after the user confirmed replacing a changed host key. */
  replaceFingerprint?: string;
}

/** A server in the server manager. Passwords are never part of it. */
export interface SavedServer {
  id: string;
  name: string;
  host: string;
  port: number;
  username: string;
}

export interface Session {
  id: number;
  label: string;
  home: string;
}

/** An open session as the app shows it, linked to the saved server it was opened from. */
export interface Connection {
  session: Session;
  serverId: string | null;
  title: string;
}

export interface CommandError {
  kind:
    | "unknown_host_key"
    | "host_key_changed"
    | "host_key"
    | "authentication"
    | "not_found"
    | "permission_denied"
    | "connection"
    | "other";
  message: string;
  fingerprint?: string;
  /** Where the previously trusted key is stored, for `host_key_changed`. */
  trustedAt?: string;
}

export function isCommandError(error: unknown): error is CommandError {
  return typeof error === "object" && error !== null && "kind" in error && "message" in error;
}

export function errorMessage(error: unknown): string {
  return isCommandError(error) ? error.message : String(error);
}

/** What to do with files that already exist at the destination. `keepBoth` only works for downloads. */
export type Conflict = "overwrite" | "skip" | "resume" | "keepBoth";

export type Direction = "upload" | "download";

export type TransferUpdate = { sessionId: number; id: number } & (
  | { type: "queued"; direction: Direction; name: string; local: string; remote: string }
  | { type: "started"; offset: number; total: number | null }
  | { type: "progress"; transferred: number; total: number | null }
  | { type: "finished"; transferred: number }
  | { type: "skipped" }
  | { type: "failed"; error: CommandError }
  | { type: "cancelled" }
);

export type ActivityLevel = "info" | "success" | "warning" | "error";

/** One line of the activity log: connections, listings, transfers and errors. */
export interface ActivityEntry {
  id: number;
  /** Unix timestamp in milliseconds. */
  time: number;
  level: ActivityLevel;
  /** Like `user@example.com`. */
  connection?: string;
  message: string;
  detail?: string;
  /** Bytes moved, for finished transfers. */
  bytes?: number;
}

export const api = {
  connect: (request: ConnectRequest) => invoke<Session>("connect", { request }),
  disconnect: (sessionId: number) => invoke<void>("disconnect", { sessionId }),
  listServers: () => invoke<SavedServer[]>("list_servers"),
  saveServers: (servers: SavedServer[]) => invoke<void>("save_servers", { servers }),
  listDirectory: (sessionId: number, path: string) => invoke<DirEntry[]>("list_directory", { sessionId, path }),
  /** The home folder when `path` is not given. */
  listLocalDirectory: (path?: string) => invoke<LocalDirectory>("list_local_directory", { path: path ?? null }),

  upload: (sessionId: number, localPaths: string[], remoteDir: string, onConflict: Conflict) =>
    invoke<void>("upload", { sessionId, localPaths, remoteDir, onConflict }),
  /** Saves to the Downloads folder when `localDir` is null. */
  download: (sessionId: number, remotePaths: string[], localDir: string | null, onConflict: Conflict) =>
    invoke<void>("download", { sessionId, remotePaths, localDir, onConflict }),
  resumeTransfer: (sessionId: number, transfer: { direction: Direction; local: string; remote: string }) =>
    invoke<void>("resume_transfer", { sessionId, transfer }),
  cancelTransfer: (sessionId: number, id: number) => invoke<void>("cancel_transfer", { sessionId, id }),
  onTransfer: (handler: (update: TransferUpdate) => void): Promise<UnlistenFn> =>
    listen<TransferUpdate>("transfer", (event) => handler(event.payload)),

  /** The entries the backend still keeps, oldest first. */
  activityLog: () => invoke<ActivityEntry[]>("activity_log"),
  clearActivityLog: () => invoke<void>("clear_activity_log"),
  onActivity: (handler: (entry: ActivityEntry) => void): Promise<UnlistenFn> =>
    listen<ActivityEntry>("activity", (event) => handler(event.payload)),
};
