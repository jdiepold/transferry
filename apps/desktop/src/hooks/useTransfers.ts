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

/** The transfer list of one connection, built from the backend's `transfer` events. */
export function useTransfers(sessionId: number, onFinished: (item: TransferItem) => void) {
  const [items, setItems] = useState<TransferItem[]>([]);
  // Updated synchronously, so consecutive events in one tick build on each other.
  const itemsRef = useRef<TransferItem[]>([]);
  const onFinishedRef = useRef(onFinished);
  onFinishedRef.current = onFinished;

  const commit = useCallback((next: TransferItem[]) => {
    itemsRef.current = next;
    setItems(next);
  }, []);

  useEffect(() => {
    const unlisten = api.onTransfer((update) => {
      if (update.sessionId !== sessionId) return;
      const next = applyUpdate(itemsRef.current, update, performance.now());
      commit(next);
      if (update.type === "finished") {
        const item = next.find((candidate) => candidate.key === keyOf(update));
        if (item) onFinishedRef.current(item);
      }
    });
    return () => {
      void unlisten.then((stop) => stop());
    };
  }, [sessionId, commit]);

  const update = (key: string, change: Partial<TransferItem>) =>
    commit(itemsRef.current.map((item) => (item.key === key ? { ...item, ...change } : item)));

  return {
    items,
    pause: (item: TransferItem) => {
      update(item.key, { pausing: true });
      void api.cancelTransfer(item.sessionId, item.id);
    },
    cancel: (item: TransferItem) => void api.cancelTransfer(item.sessionId, item.id),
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

function applyUpdate(items: TransferItem[], update: TransferUpdate, now: number): TransferItem[] {
  const key = keyOf(update);
  if (update.type === "queued") {
    const { sessionId, id, direction, name, local, remote } = update;
    return [
      ...items,
      {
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
      },
    ];
  }
  return items.map((item) => {
    if (item.key !== key) return item;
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
  });
}

function measureSpeed(item: TransferItem, transferred: number, now: number) {
  const sample = { time: now, bytes: transferred };
  if (!item.sample || now <= item.sample.time) return { transferred, sample };
  const current = ((transferred - item.sample.bytes) * 1000) / (now - item.sample.time);
  const speed = item.speed === null ? current : item.speed * 0.8 + current * 0.2;
  return { transferred, sample, speed };
}
