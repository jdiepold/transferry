import { useCallback, useEffect, useState } from "react";
import { type Crumb, type DirEntry, errorMessage } from "../lib/api";
import { sortEntries } from "../lib/format";

export interface Listing {
  path: string;
  crumbs: Crumb[];
  entries: DirEntry[];
}

/**
 * Loads a directory and keeps a browser-like back/forward history.
 * `load` must be stable (wrap it in `useCallback`); `undefined` asks for its default directory.
 */
export function useDirectory(load: (path: string | undefined) => Promise<Listing>) {
  const [history, setHistory] = useState<{ stack: (string | undefined)[]; index: number }>({
    stack: [undefined],
    index: 0,
  });
  const [listing, setListing] = useState<Listing | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [generation, setGeneration] = useState(0);
  const requested = history.stack[history.index];

  // biome-ignore lint/correctness/useExhaustiveDependencies: `generation` only exists to trigger reloads.
  useEffect(() => {
    let current = true;
    setLoading(true);
    load(requested)
      .then((result) => {
        if (!current) return;
        setListing({ ...result, entries: sortEntries(result.entries) });
        setError(null);
      })
      .catch((caught) => current && setError(errorMessage(caught)))
      .finally(() => current && setLoading(false));
    return () => {
      current = false;
    };
  }, [load, requested, generation]);

  const open = useCallback((path: string) => {
    setHistory(({ stack, index }) =>
      stack[index] === path ? { stack, index } : { stack: [...stack.slice(0, index + 1), path], index: index + 1 },
    );
  }, []);

  return {
    listing,
    error,
    loading,
    open,
    canGoBack: history.index > 0,
    canGoForward: history.index < history.stack.length - 1,
    back: () => setHistory(({ stack, index }) => ({ stack, index: Math.max(0, index - 1) })),
    forward: () => setHistory(({ stack, index }) => ({ stack, index: Math.min(stack.length - 1, index + 1) })),
    reload: useCallback(() => setGeneration((value) => value + 1), []),
  };
}

export type Directory = ReturnType<typeof useDirectory>;
