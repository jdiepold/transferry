import { useCallback, useEffect, useRef, useState } from "react";
import { api, errorMessage, type SavedServer } from "../lib/api";

/** The saved servers, loaded once and written back on every change. */
export function useServers() {
  const [servers, setServers] = useState<SavedServer[]>([]);
  const [error, setError] = useState<string | null>(null);
  // The latest list, so changes made in quick succession build on each other.
  const serversRef = useRef<SavedServer[]>([]);

  const commit = useCallback(async (next: SavedServer[]) => {
    const previous = serversRef.current;
    serversRef.current = next;
    setServers(next);
    try {
      await api.saveServers(next);
      setError(null);
    } catch (caught) {
      serversRef.current = previous;
      setServers(previous);
      setError(errorMessage(caught));
      throw caught;
    }
  }, []);

  useEffect(() => {
    api
      .listServers()
      .then((loaded) => {
        serversRef.current = loaded;
        setServers(loaded);
      })
      .catch((caught) => setError(errorMessage(caught)));
  }, []);

  return {
    servers,
    error,
    /** Adds the server, or replaces the one with the same id. */
    save: (server: SavedServer) => {
      const current = serversRef.current;
      const exists = current.some((candidate) => candidate.id === server.id);
      return commit(
        exists ? current.map((candidate) => (candidate.id === server.id ? server : candidate)) : [...current, server],
      );
    },
    /** Also removes the server's password and passphrase from the keychain, so nothing is left behind. */
    remove: async (id: string) => {
      const server = serversRef.current.find((candidate) => candidate.id === id);
      try {
        await api.forgetSecrets(id);
      } catch (caught) {
        // Without a saved secret there is nothing to lose, e.g. on a system without a keychain.
        if (server?.passwordSaved || server?.passphraseSaved) throw caught;
      }
      await commit(serversRef.current.filter((candidate) => candidate.id !== id));
    },
  };
}
