import { useEffect, useState } from "react";
import { api, type DirEntry, isCommandError, type Session } from "../lib/api";

interface Props {
  session: Session;
  onDisconnect: () => void;
}

export function FileBrowser({ session, onDisconnect }: Props) {
  const [path, setPath] = useState(session.home);
  const [entries, setEntries] = useState<DirEntry[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    let current = true;
    setLoading(true);
    api
      .listDirectory(session.id, path)
      .then((list) => {
        if (!current) return;
        setEntries(sortEntries(list));
        setError(null);
      })
      .catch((caught) => current && setError(isCommandError(caught) ? caught.message : String(caught)))
      .finally(() => current && setLoading(false));
    return () => {
      current = false;
    };
  }, [session.id, path]);

  const parent = path === "/" ? null : path.slice(0, path.lastIndexOf("/")) || "/";

  return (
    <>
      <header className="flex items-center gap-3 border-b border-neutral-200 px-4 py-2 dark:border-neutral-800">
        <button
          type="button"
          disabled={!parent}
          onClick={() => parent && setPath(parent)}
          className="rounded px-2 py-1 text-sm hover:bg-neutral-500/10 disabled:opacity-30"
          aria-label="Parent directory"
        >
          ↑
        </button>
        <span className="flex-1 truncate font-mono text-sm select-text">{path}</span>
        <span className="text-sm text-neutral-500">{session.label}</span>
        <button type="button" onClick={onDisconnect} className="rounded px-2 py-1 text-sm hover:bg-neutral-500/10">
          Disconnect
        </button>
      </header>

      {error && <p className="m-4 rounded-md bg-red-500/10 p-3 text-sm text-red-600 dark:text-red-400">{error}</p>}

      <div className={`flex-1 overflow-auto ${loading ? "opacity-60" : ""}`}>
        <table className="w-full text-sm">
          <thead className="sticky top-0 bg-white text-left text-xs text-neutral-500 dark:bg-neutral-900">
            <tr>
              <th className="px-4 py-1.5 font-medium">Name</th>
              <th className="w-28 px-4 py-1.5 text-right font-medium">Size</th>
              <th className="w-44 px-4 py-1.5 font-medium">Modified</th>
            </tr>
          </thead>
          <tbody>
            {entries.map((entry) => (
              <tr
                key={entry.path}
                onDoubleClick={() => entry.kind === "directory" && setPath(entry.path)}
                className="odd:bg-neutral-500/5 hover:bg-sky-500/10"
              >
                <td className="truncate px-4 py-1">
                  <span className="mr-2">{entry.kind === "directory" ? "📁" : "📄"}</span>
                  {entry.name}
                </td>
                <td className="px-4 py-1 text-right tabular-nums text-neutral-500">
                  {entry.kind === "file" && entry.size !== null ? formatSize(entry.size) : ""}
                </td>
                <td className="px-4 py-1 tabular-nums text-neutral-500">
                  {entry.modified ? new Date(entry.modified * 1000).toLocaleString() : ""}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </>
  );
}

function sortEntries(entries: DirEntry[]) {
  return [...entries].sort((a, b) => {
    if ((a.kind === "directory") !== (b.kind === "directory")) return a.kind === "directory" ? -1 : 1;
    return a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: "base" });
  });
}

function formatSize(bytes: number) {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let size = bytes;
  let unit = 0;
  while (size >= 1000 && unit < units.length - 1) {
    size /= 1000;
    unit++;
  }
  return `${size.toFixed(unit === 0 ? 0 : 1)} ${units[unit]}`;
}
