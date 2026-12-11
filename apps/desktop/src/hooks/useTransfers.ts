import { useCallback, useEffect, useRef, useState } from "react";
import { api, type Direction, type TransferUpdate } from "../lib/api";

export type TransferStatus = "queued" | "active" | "done" | "skipped" | "failed" | "paused" | "cancelled";

export interface TransferItem {
  key: string;
  sessionId: number;
  id: number;
  direction: Direction;
  name: string;
  local: string;
  remote: string;
  status: TransferStatus;
  transferred: number;
  total: number | null;
  /** Smoothed bytes per second while active. */
  speed: number | null;
  error?: string;
  /** Set when the user paused it, so the cancellation shows as "paused". */
  pausing?: boolean;
  sample?: { time: number; bytes: number };
}

const keyOf = (update: { sessionId: number; id: number }) => `${update.sessionId}:${update.id}`;

/**
 * The transfer list of one connection, built from the backend's `transfers` events.
 * `onFinished` gets the transfers that finished in each batch of updates.
 */
export function useTransfers(sessionId: number, onFinished: (items: TransferItem[]) => void) {
  const [items, setItems] = useState<TransferItem[]>([]);
  // Updated synchronously, so consecutive batches build on each other.
  const itemsRef = useRef<TransferItem[]>([]);
  // Where each transfer sits in `itemsRef`, so an update for one of 50,000 transfers needs no search.
  const positionsRef = useRef(new Map<string, number>());
  const onFinishedRef = useRef(onFinished);
  onFinishedRef.current = onFinished;

  /** Pass `positions` only when every item kept its place. */
  const commit = useCallback((next: TransferItem[], positions?: Map<string, number>) => {
    itemsRef.current = next;
    positionsRef.current = positions ?? new Map(next.map((item, position) => [item.key, position]));
    setItems(next);
  }, []);

  useEffect(() => {
    const unlisten = api.onTransfers((updates) => {
      const now = performance.now();
      const next = itemsRef.current.slice();
      const positions = positionsRef.current;
      const finished: TransferItem[] = [];
      for (const update of updates) {
        if (update.sessionId !== sessionId) continue;
        const key = keyOf(update);
        if (update.type === "queued") {
          positions.set(key, next.length);
          next.push(queuedItem(key, update));
          continue;
        }
        const position = positions.get(key);
        if (position === undefined) continue;
        next[position] = applyUpdate(next[position], update, now);
        if (update.type === "finished") finished.push(next[position]);
      }
      commit(next, positions);
      if (finished.length > 0) onFinishedRef.current(finished);
    });
    return () => {
      void unlisten.then((stop) => stop());
    };
  }, [sessionId, commit]);

  const update = (key: string, change: Partial<TransferItem>) =>
    commit(
      itemsRef.current.map((item) => (item.key === key ? { ...item, ...change } : item)),
      positionsRef.current,
    );

  return {
    items,
    pause: (item: TransferItem) => {
      update(item.key, { pausing: true });
      void api.cancelTransfer(item.sessionId, item.id);
    },
    cancel: (item: TransferItem) => void api.cancelTransfer(item.sessionId, item.id),
    /** Stops every waiting and running transfer of this connection. */
    cancelAll: () => void api.cancelAllTransfers(sessionId),
    /** Queues it again, continuing where it stopped. It reappears at the end of the list. */
    resume: (item: TransferItem) => {
      commit(itemsRef.current.filter((candidate) => candidate.key !== item.key));
      api
        .resumeTransfer(item.sessionId, { direction: item.direction, local: item.local, remote: item.remote })
        .catch((caught) => commit([...itemsRef.current, { ...item, status: "failed", error: String(caught) }]));
    },
    clearFinished: () =>
      commit(itemsRef.current.filter((item) => item.status === "queued" || item.status === "active")),
  };
}

function queuedItem(key: string, update: Extract<TransferUpdate, { type: "queued" }>): TransferItem {
  const { sessionId, id, direction, name, local, remote } = update;
  return {
    key,
    sessionId,
    id,
    direction,
    name,
    local,
    remote,
    status: "queued",
    transferred: 0,
    total: null,
    speed: null,
  };
}

function applyUpdate(item: TransferItem, update: TransferUpdate, now: number): TransferItem {
  switch (update.type) {
    case "started":
      return {
        ...item,
        status: "active",
        transferred: update.offset,
        total: update.total,
        sample: { time: now, bytes: update.offset },
      };
    case "progress":
      return { ...item, ...measureSpeed(item, update.transferred, now), total: update.total };
    case "finished":
      return { ...item, status: "done", transferred: update.transferred, speed: null };
    case "skipped":
      return { ...item, status: "skipped" };
    case "failed":
      return { ...item, status: "failed", error: update.error.message, speed: null };
    case "cancelled":
      return { ...item, status: item.pausing ? "paused" : "cancelled", pausing: false, speed: null };
    default:
      return item;
  }
}

function measureSpeed(item: TransferItem, transferred: number, now: number) {
  const sample = { time: now, bytes: transferred };
  if (!item.sample || now <= item.sample.time) return { transferred, sample };
  const current = ((transferred - item.sample.bytes) * 1000) / (now - item.sample.time);
  const speed = item.speed === null ? current : item.speed * 0.8 + current * 0.2;
  return { transferred, sample, speed };
}
