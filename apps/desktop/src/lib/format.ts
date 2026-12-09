import type { Crumb, DirEntry, EntryKind } from "./api";

/** Decimal units, like Finder and Explorer's size column. */
export function formatSize(bytes: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let size = bytes;
  let unit = 0;
  while (size >= 1000 && unit < units.length - 1) {
    size /= 1000;
    unit++;
  }
  return `${size.toFixed(unit === 0 ? 0 : 1)} ${units[unit]}`;
}

export function formatDate(seconds: number): string {
  const date = new Date(seconds * 1000);
  const time = date.toLocaleTimeString(undefined, { hour: "2-digit", minute: "2-digit" });
  const today = new Date();
  const yesterday = new Date(today);
  yesterday.setDate(today.getDate() - 1);

  if (date.toDateString() === today.toDateString()) return `Today, ${time}`;
  if (date.toDateString() === yesterday.toDateString()) return `Yesterday, ${time}`;
  const sameYear = date.getFullYear() === today.getFullYear();
  const day = date.toLocaleDateString(undefined, {
    month: "short",
    day: "numeric",
    year: sameYear ? undefined : "numeric",
  });
  return sameYear ? `${day}, ${time}` : day;
}

/** `ls -l` style, e.g. `drwxr-xr-x`. */
export function formatPermissions(mode: number | null, kind: EntryKind): string {
  if (mode === null) return "";
  const type = kind === "directory" ? "d" : kind === "symlink" ? "l" : "-";
  const bits = ["r", "w", "x", "r", "w", "x", "r", "w", "x"]
    .map((flag, index) => (mode & (1 << (8 - index)) ? flag : "-"))
    .join("");
  return type + bits;
}

export function formatDuration(seconds: number): string {
  if (seconds < 60) return `${Math.max(1, Math.round(seconds))} s`;
  if (seconds < 3600) return `${Math.round(seconds / 60)} min`;
  const hours = Math.floor(seconds / 3600);
  return `${hours} h ${Math.round((seconds % 3600) / 60)} min`;
}

export function sortEntries(entries: DirEntry[]): DirEntry[] {
  return [...entries].sort((a, b) => {
    if ((a.kind === "directory") !== (b.kind === "directory")) return a.kind === "directory" ? -1 : 1;
    return a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: "base" });
  });
}

export function remoteParent(path: string): string {
  if (path === "/") return "/";
  return path.slice(0, path.lastIndexOf("/")) || "/";
}

export function remoteCrumbs(path: string): Crumb[] {
  const crumbs: Crumb[] = [{ name: "/", path: "/" }];
  let current = "";
  for (const name of path.split("/").filter(Boolean)) {
    current += `/${name}`;
    crumbs.push({ name, path: current });
  }
  return crumbs;
}

/** The last part of a local path, with either separator. */
export function localName(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).pop() ?? path;
}

export function localParent(path: string): string {
  const cut = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return cut <= 0 ? path.slice(0, cut + 1) : path.slice(0, cut);
}

export function plural(count: number, word: string): string {
  return `${count} ${word}${count === 1 ? "" : "s"}`;
}
