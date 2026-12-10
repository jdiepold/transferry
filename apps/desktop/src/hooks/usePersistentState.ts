import { useEffect, useState } from "react";

/** State that survives restarts, for layout choices like pane sizes. Keep values small and JSON-friendly. */
export function usePersistentState<T>(key: string, initial: T) {
  const storageKey = `transferry.${key}`;
  const [value, setValue] = useState<T>(() => {
    try {
      const stored = localStorage.getItem(storageKey);
      return stored === null ? initial : (JSON.parse(stored) as T);
    } catch {
      return initial;
    }
  });

  useEffect(() => {
    localStorage.setItem(storageKey, JSON.stringify(value));
  }, [storageKey, value]);

  return [value, setValue] as const;
}
