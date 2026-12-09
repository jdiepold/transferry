import { invoke } from "@tauri-apps/api/core";

export type EntryKind = "file" | "directory" | "symlink" | "other";

export interface DirEntry {
  name: string;
  path: string;
  kind: EntryKind;
  size: number | null;
  /** Unix timestamp in seconds. */
  modified: number | null;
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

export interface Session {
  id: number;
  label: string;
  home: string;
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

export const api = {
  connect: (request: ConnectRequest) => invoke<Session>("connect", { request }),
  disconnect: (sessionId: number) => invoke<void>("disconnect", { sessionId }),
  listDirectory: (sessionId: number, path: string) => invoke<DirEntry[]>("list_directory", { sessionId, path }),
};
