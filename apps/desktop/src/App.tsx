import { useEffect, useState } from "react";
import { isShortcut } from "./components/layout";
import { NEW_SERVER, ServerManager } from "./components/ServerManager";
import { Sidebar } from "./components/Sidebar";
import { Workspace } from "./components/Workspace";
import { usePersistentState } from "./hooks/usePersistentState";
import { useServers } from "./hooks/useServers";
import { api, type Connection } from "./lib/api";
import { forgetServerFolders } from "./lib/lastFolders";

export function App() {
  const servers = useServers();
  const [connections, setConnections] = useState<Connection[]>([]);
  const [activeId, setActiveId] = useState<number | null>(null);
  const [showManager, setShowManager] = useState(true);
  const [managerSelection, setManagerSelection] = useState<string | null>(null);
  // A new object for every request, so asking again for the same server connects again.
  const [connectRequest, setConnectRequest] = useState<{ serverId: string } | null>(null);
  const [sidebarOpen, setSidebarOpen] = usePersistentState("layout.sidebarOpen", true);

  const active = connections.find((connection) => connection.session.id === activeId);
  const managerShown = showManager || !active;
  // Until the user picks something, the first saved server is ready to connect.
  const selected = managerSelection ?? servers.servers[0]?.id ?? NEW_SERVER;

  useEffect(() => {
    if (managerShown) return;
    const toggle = (event: KeyboardEvent) => {
      if (isShortcut(event, "b")) {
        event.preventDefault();
        setSidebarOpen((open) => !open);
      }
    };
    window.addEventListener("keydown", toggle);
    return () => window.removeEventListener("keydown", toggle);
  }, [managerShown, setSidebarOpen]);

  function activate(sessionId: number) {
    setActiveId(sessionId);
    setShowManager(false);
  }

  function openManager(serverId?: string) {
    if (serverId) setManagerSelection(serverId);
    setShowManager(true);
  }

  /** Selects the server and connects right away when the keychain holds what it needs. */
  function connectTo(serverId: string) {
    openManager(serverId);
    setConnectRequest({ serverId });
  }

  async function disconnect(sessionId: number) {
    const remaining = connections.filter((connection) => connection.session.id !== sessionId);
    setConnections(remaining);
    if (sessionId === activeId) {
      // Show the next open connection, or the server manager when this was the last one.
      setActiveId(remaining[0]?.session.id ?? null);
      if (remaining.length === 0) setShowManager(true);
    }
    // Transfers on this connection are cancelled by the backend.
    await api.disconnect(sessionId).catch(() => {});
  }

  return (
    <div className="flex h-full gap-2.5 p-2.5">
      {!managerShown && sidebarOpen && (
        <Sidebar
          connections={connections}
          activeId={activeId}
          servers={servers.servers}
          onActivate={activate}
          onDisconnect={(sessionId) => void disconnect(sessionId)}
          onConnectTo={connectTo}
          onOpenManager={() => openManager()}
          onCollapse={() => setSidebarOpen(false)}
        />
      )}

      {/* Workspaces stay mounted while hidden, so switching back keeps folders, selection and transfers. */}
      {connections.map((connection) => (
        <Workspace
          key={connection.session.id}
          session={connection.session}
          serverId={connection.serverId}
          title={connection.title}
          active={!managerShown && connection.session.id === activeId}
          sidebarOpen={sidebarOpen}
          onShowSidebar={() => setSidebarOpen(true)}
        />
      ))}

      {managerShown && (
        <ServerManager
          servers={servers.servers}
          storageError={servers.error}
          connections={connections}
          selected={selected}
          onSelect={setManagerSelection}
          connectRequest={connectRequest}
          onConnectTo={connectTo}
          onConnectRequestHandled={() => setConnectRequest(null)}
          onSave={servers.save}
          onRemove={async (id) => {
            await servers.remove(id);
            forgetServerFolders(id);
          }}
          onConnected={(connection) => {
            setConnections((current) => [...current, connection]);
            activate(connection.session.id);
          }}
          onOpen={activate}
          onDisconnect={(sessionId) => void disconnect(sessionId)}
          onBack={active ? () => setShowManager(false) : undefined}
        />
      )}
    </div>
  );
}
