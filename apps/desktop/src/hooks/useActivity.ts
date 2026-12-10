import { useCallback, useEffect, useState } from "react";
import { type ActivityEntry, api } from "../lib/api";

/** Matches what the backend keeps. */
const KEPT_ENTRIES = 2000;

/**
 * The activity log: what the backend kept before this component mounted, then live entries.
 * Works wherever it is mounted, since the backend holds the history.
 */
export function useActivity() {
  const [entries, setEntries] = useState<ActivityEntry[]>([]);

  useEffect(() => {
    let active = true;
    // Listen first and merge by id, so nothing between loading and listening gets lost or doubled.
    const unlisten = api.onActivity((entry) => {
      if (active) setEntries((current) => merge(current, [entry]));
    });
    void api.activityLog().then((history) => {
      if (active) setEntries((current) => merge(history, current));
    });
    return () => {
      active = false;
      void unlisten.then((stop) => stop());
    };
  }, []);

  const clear = useCallback(() => {
    setEntries([]);
    void api.clearActivityLog();
  }, []);

  return { entries, clear };
}

function merge(older: ActivityEntry[], newer: ActivityEntry[]): ActivityEntry[] {
  const last = older.at(-1)?.id ?? -1;
  const merged = [...older, ...newer.filter((entry) => entry.id > last)];
  return merged.length > KEPT_ENTRIES ? merged.slice(-KEPT_ENTRIES) : merged;
}
