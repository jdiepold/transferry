import { useState } from "react";
import { ConnectForm } from "./components/ConnectForm";
import { FileBrowser } from "./components/FileBrowser";
import { api, type Session } from "./lib/api";

export function App() {
  const [session, setSession] = useState<Session | null>(null);

  async function disconnect() {
    if (!session) return;
    await api.disconnect(session.id).catch(() => {});
    setSession(null);
  }

  return (
    <main className="flex h-screen flex-col">
      {session ? <FileBrowser session={session} onDisconnect={disconnect} /> : <ConnectForm onConnected={setSession} />}
    </main>
  );
}
