import { useState } from "react";
import { ConnectForm } from "./components/ConnectForm";
import { Workspace } from "./components/Workspace";
import { api, type Session } from "./lib/api";

export function App() {
  const [session, setSession] = useState<Session | null>(null);

  async function disconnect() {
    if (!session) return;
    await api.disconnect(session.id).catch(() => {});
    setSession(null);
  }

  return session ? <Workspace session={session} onDisconnect={disconnect} /> : <ConnectForm onConnected={setSession} />;
}
