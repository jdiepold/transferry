import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useCallback, useEffect, useRef, useState } from "react";
import type { DirEntry } from "../lib/api";

export type PaneId = "local" | "remote";

/** The pane under a point in CSS pixels, found through its `data-pane` attribute. */
function paneAt(x: number, y: number): PaneId | null {
  const pane = document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-pane]")?.dataset.pane;
  return pane === "local" || pane === "remote" ? pane : null;
}

/** The folder row under a point, found through its `data-folder` attribute. */
function folderAt(x: number, y: number): string | null {
  return document.elementFromPoint(x, y)?.closest<HTMLElement>("[data-folder]")?.dataset.folder ?? null;
}

/**
 * Files dragged in from Finder or Explorer. Tauri hands over real paths, which
 * the browser's own drop events would not.
 */
export function useFileDrop(onDrop: (paths: string[], pane: PaneId | null) => void) {
  const [over, setOver] = useState<PaneId | "window" | null>(null);
  const onDropRef = useRef(onDrop);
  onDropRef.current = onDrop;

  useEffect(() => {
    const unlisten = getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === "leave") {
        setOver(null);
        return;
      }
      const { x, y } = payload.position.toLogical(window.devicePixelRatio);
      const pane = paneAt(x, y);
      if (payload.type === "drop") {
        setOver(null);
        onDropRef.current(payload.paths, pane);
      } else {
        setOver(pane ?? "window");
      }
    });
    return () => {
      void unlisten.then((stop) => stop());
    };
  }, []);

  return over;
}

interface PaneDrag {
  source: PaneId;
  entries: DirEntry[];
  x: number;
  y: number;
  over: PaneId | null;
  /** A folder row under the pointer that is not itself being dragged. */
  folder: string | null;
}

/**
 * Dragging rows to the other pane, or onto a folder row. Built on pointer
 * events, because HTML5 drag and drop conflicts with Tauri's file drop on Windows.
 */
export function usePaneDrag(onDrop: (entries: DirEntry[], from: PaneId, to: PaneId, folder: string | null) => void) {
  const [drag, setDrag] = useState<PaneDrag | null>(null);
  const onDropRef = useRef(onDrop);
  onDropRef.current = onDrop;

  const start = useCallback((source: PaneId, entries: DirEntry[], x: number, y: number) => {
    const dragged = new Set(entries.map((entry) => entry.path));
    const targetFolder = (x: number, y: number) => {
      const folder = folderAt(x, y);
      return folder && !dragged.has(folder) ? folder : null;
    };
    setDrag({ source, entries, x, y, over: paneAt(x, y), folder: targetFolder(x, y) });

    const move = (event: PointerEvent) =>
      setDrag(
        (current) =>
          current && {
            ...current,
            x: event.clientX,
            y: event.clientY,
            over: paneAt(event.clientX, event.clientY),
            folder: targetFolder(event.clientX, event.clientY),
          },
      );
    const stop = (event: PointerEvent) => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", stop);
      window.removeEventListener("pointercancel", stop);
      setDrag(null);
      if (event.type !== "pointerup") return;
      const target = paneAt(event.clientX, event.clientY);
      const folder = targetFolder(event.clientX, event.clientY);
      if (target && (target !== source || folder)) onDropRef.current(entries, source, target, folder);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", stop);
    window.addEventListener("pointercancel", stop);
  }, []);

  return { drag, start };
}
