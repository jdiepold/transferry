import { type KeyboardEvent, type PointerEvent, useRef } from "react";
import type { Directory } from "../hooks/useDirectory";
import type { PaneId } from "../hooks/useDragAndDrop";
import type { DirEntry } from "../lib/api";
import { formatDate, formatPermissions, formatSize } from "../lib/format";
import { FileIcon, FolderIcon } from "./Icons";

interface Props {
  pane: PaneId;
  label: string;
  directory: Directory;
  filter?: string;
  selection: Set<string>;
  onSelectionChange: (selection: Set<string>) => void;
  showPermissions?: boolean;
  dropHint?: string;
  highlighted: boolean;
  /** The folder row that rows dragged within this pane would be moved into. */
  dropFolder?: string | null;
  onDragOut: (entries: DirEntry[], x: number, y: number) => void;
  /** Right-click on a row, or on the empty area with `entry` null. */
  onContextMenu: (entry: DirEntry | null, x: number, y: number) => void;
  onCommand: (command: PaneCommand) => void;
}

export type PaneCommand = "rename" | "delete" | "newFolder";

const DRAG_THRESHOLD = 5;
const isMac = navigator.userAgent.includes("Mac");

export function FilePane({
  pane,
  label,
  directory,
  filter = "",
  selection,
  onSelectionChange,
  showPermissions = false,
  dropHint,
  highlighted,
  dropFolder = null,
  onDragOut,
  onContextMenu,
  onCommand,
}: Props) {
  const anchor = useRef<string | null>(null);
  const { listing, error, loading } = directory;
  const needle = filter.trim().toLowerCase();
  const visible = (listing?.entries ?? []).filter((entry) => entry.name.toLowerCase().includes(needle));
  const columns = showPermissions ? "minmax(0,1fr) 88px 150px 104px" : "minmax(0,1fr) 80px 136px";

  function select(entry: DirEntry, event: { metaKey: boolean; ctrlKey: boolean; shiftKey: boolean }) {
    const toggle = event.metaKey || event.ctrlKey;
    const paths = visible.map((candidate) => candidate.path);
    const from = anchor.current ? paths.indexOf(anchor.current) : -1;
    const to = paths.indexOf(entry.path);
    if (event.shiftKey && from >= 0 && to >= 0) {
      const range = paths.slice(Math.min(from, to), Math.max(from, to) + 1);
      onSelectionChange(new Set(toggle ? [...selection, ...range] : range));
      return;
    }
    anchor.current = entry.path;
    if (!toggle) {
      onSelectionChange(new Set([entry.path]));
      return;
    }
    const next = new Set(selection);
    if (!next.delete(entry.path)) next.add(entry.path);
    onSelectionChange(next);
  }

  function open(entry: DirEntry) {
    if (entry.kind === "directory" || entry.kind === "symlink") directory.open(entry.path);
  }

  function onRowPointerDown(event: PointerEvent, entry: DirEntry) {
    // Control-click opens the context menu on macOS instead of selecting.
    if (event.button !== 0 || (isMac && event.ctrlKey)) return;
    if (event.metaKey || event.ctrlKey || event.shiftKey) {
      select(entry, event);
      return;
    }
    const wasSelected = selection.has(entry.path);
    if (!wasSelected) select(entry, event);
    const dragged = wasSelected ? visible.filter((candidate) => selection.has(candidate.path)) : [entry];
    const start = { x: event.clientX, y: event.clientY };

    const move = (moveEvent: globalThis.PointerEvent) => {
      if (Math.hypot(moveEvent.clientX - start.x, moveEvent.clientY - start.y) < DRAG_THRESHOLD) return;
      cleanup();
      onDragOut(dragged, moveEvent.clientX, moveEvent.clientY);
    };
    const up = () => {
      cleanup();
      // A plain click on a selected row narrows a multi-selection down to that row.
      if (wasSelected) select(entry, { metaKey: false, ctrlKey: false, shiftKey: false });
    };
    const cleanup = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  }

  function onKeyDown(event: KeyboardEvent) {
    const selected = visible.filter((entry) => selection.has(entry.path));
    if (event.key === "Escape") {
      onSelectionChange(new Set());
    } else if (event.key === "a" && (event.metaKey || event.ctrlKey)) {
      event.preventDefault();
      onSelectionChange(new Set(visible.map((entry) => entry.path)));
    } else if (event.key === "Enter" && selected.length === 1) {
      open(selected[0]);
    } else if (event.key === "F2" && selected.length === 1) {
      event.preventDefault();
      onCommand("rename");
    } else if (
      selected.length > 0 &&
      (event.key === "Delete" || (event.key === "Backspace" && (event.metaKey || event.ctrlKey)))
    ) {
      event.preventDefault();
      onCommand("delete");
    } else if (event.key.toLowerCase() === "n" && event.shiftKey && (event.metaKey || event.ctrlKey)) {
      event.preventDefault();
      onCommand("newFolder");
    } else if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      const last = selected.at(event.key === "ArrowDown" ? -1 : 0);
      const index = last ? visible.indexOf(last) + (event.key === "ArrowDown" ? 1 : -1) : 0;
      const next = visible[Math.min(Math.max(index, 0), visible.length - 1)];
      if (next) select(next, { metaKey: false, ctrlKey: false, shiftKey: false });
    }
  }

  return (
    <div
      data-pane={pane}
      className={`glass flex min-h-0 flex-1 flex-col overflow-hidden rounded-2xl transition-shadow ${
        highlighted ? "ring-2 ring-(--accent)" : ""
      }`}
    >
      <div
        className="grid gap-3 border-b border-(--line) px-[18px] py-2.5 text-[11px] font-semibold text-(--muted)"
        style={{ gridTemplateColumns: columns }}
      >
        <span>Name</span>
        <span className="text-right">Size</span>
        <span>Modified</span>
        {showPermissions && <span>Permissions</span>}
      </div>

      <div
        role="listbox"
        aria-label={`Files in ${label}`}
        aria-multiselectable
        tabIndex={0}
        onKeyDown={onKeyDown}
        onPointerDown={(event) => event.target === event.currentTarget && onSelectionChange(new Set())}
        onContextMenu={(event) => {
          if (event.target !== event.currentTarget) return;
          event.preventDefault();
          onSelectionChange(new Set());
          onContextMenu(null, event.clientX, event.clientY);
        }}
        className={`min-h-0 flex-1 overflow-y-auto px-1.5 py-1 outline-none ${loading ? "opacity-60" : ""}`}
      >
        {error ? (
          <p className="m-3 rounded-lg bg-red-500/10 p-3 text-sm wrap-anywhere text-(--danger)">{error}</p>
        ) : listing && visible.length === 0 ? (
          <p className="p-6 text-center text-sm text-(--muted)">
            {needle ? "No files match the filter." : "This folder is empty."}
          </p>
        ) : (
          visible.map((entry) => {
            const selected = selection.has(entry.path);
            const dropTarget = entry.kind === "directory" && entry.path === dropFolder;
            return (
              <div
                key={entry.path}
                role="option"
                aria-selected={selected}
                tabIndex={-1}
                data-folder={entry.kind === "directory" ? entry.path : undefined}
                onPointerDown={(event) => onRowPointerDown(event, entry)}
                onContextMenu={(event) => {
                  event.preventDefault();
                  // Like Finder: right-clicking outside the selection acts on that row alone.
                  if (!selected) select(entry, { metaKey: false, ctrlKey: false, shiftKey: false });
                  onContextMenu(entry, event.clientX, event.clientY);
                }}
                onDoubleClick={() => open(entry)}
                onKeyDown={(event) => event.key === " " && select(entry, event)}
                className={`grid h-[30px] items-center gap-3 rounded-lg px-3 text-[13px] ${
                  selected ? "bg-(--accent) text-white" : "hover:bg-(--hover)"
                } ${dropTarget ? "ring-2 ring-(--accent) ring-inset" : ""}`}
                style={{ gridTemplateColumns: columns }}
              >
                <span className="flex min-w-0 items-center gap-2">
                  {entry.kind === "directory" ? <FolderIcon size={17} /> : <FileIcon size={17} />}
                  <span className="truncate">{entry.name}</span>
                </span>
                <span className={`text-right tabular-nums ${selected ? "" : "text-(--muted)"}`}>
                  {entry.kind === "file" && entry.size !== null ? formatSize(entry.size) : "—"}
                </span>
                <span className={`truncate ${selected ? "" : "text-(--muted)"}`}>
                  {entry.modified ? formatDate(entry.modified) : ""}
                </span>
                {showPermissions && (
                  <span className={`font-mono text-xs ${selected ? "" : "text-(--muted)"}`}>
                    {formatPermissions(entry.permissions, entry.kind)}
                  </span>
                )}
              </div>
            );
          })
        )}
      </div>

      {dropHint && (
        <div
          className={`mx-3 mb-3 rounded-[10px] border-[1.5px] border-dashed p-2.5 text-center text-xs transition-colors ${
            highlighted
              ? "border-(--accent) bg-(--accent-soft) text-(--text)"
              : "border-(--accent)/45 bg-(--accent-soft)/40 text-(--muted)"
          }`}
        >
          {dropHint}
        </div>
      )}
    </div>
  );
}
