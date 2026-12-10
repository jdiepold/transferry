import type { Connection, SavedServer } from "../lib/api";
import { PowerIcon, ServerIcon, ServersIcon, SidebarIcon } from "./Icons";
import { isMac, sidebarShortcut } from "./layout";

/**
 * Room for the window buttons, which `trafficLightPosition` in tauri.conf.json
 * places inside the sidebar, centered on the toolbar row.
 */
const TRAFFIC_LIGHT_CLEARANCE = 48;

interface Props {
  connections: Connection[];
  activeId: number | null;
  servers: SavedServer[];
  /** The saved server being connected to, if any. */
  connectingId: string | null;
  onActivate: (sessionId: number) => void;
  onDisconnect: (sessionId: number) => void;
  /** Opens the server manager with this saved server selected and connects, if its password is saved. */
  onConnectTo: (serverId: string) => void;
  onOpenManager: () => void;
  onCollapse: () => void;
}

export function Sidebar({
  connections,
  activeId,
  servers,
  connectingId,
  onActivate,
  onDisconnect,
  onConnectTo,
  onOpenManager,
  onCollapse,
}: Props) {
  const idle = servers.filter((server) => !connections.some((connection) => connection.serverId === server.id));

  return (
    <aside
      data-tauri-drag-region
      className="glass relative flex w-[224px] shrink-0 flex-col rounded-2xl px-2.5 pb-3.5"
      style={{ paddingTop: isMac ? TRAFFIC_LIGHT_CLEARANCE : 14 }}
    >
      <button
        type="button"
        aria-label={`Hide sidebar (${sidebarShortcut})`}
        title={`Hide sidebar (${sidebarShortcut})`}
        onClick={onCollapse}
        className="pill absolute top-2.5 right-2 w-8 justify-center p-0 text-(--muted) hover:bg-(--hover) hover:text-(--text)"
      >
        <SidebarIcon size={17} />
      </button>

      <h2 className="mx-2 mb-1.5 text-[11px] font-semibold tracking-wider text-(--muted) uppercase">Connections</h2>
      <nav aria-label="Open connections" className="flex flex-col gap-0.5">
        {connections.map(({ session, title }) => (
          <div
            key={session.id}
            className={`group flex items-center rounded-[10px] ${
              session.id === activeId ? "bg-(--accent-soft)" : "hover:bg-(--hover)"
            }`}
          >
            <button
              type="button"
              aria-current={session.id === activeId}
              onClick={() => onActivate(session.id)}
              className="flex min-w-0 flex-1 items-center gap-2.5 p-2 text-left"
            >
              <ServerIcon size={18} className="shrink-0 text-(--accent)" />
              <span className="min-w-0 flex-1">
                <span className="block truncate text-[13px] font-medium">{title}</span>
                <span className="block truncate text-[11px] text-(--muted)">{session.label}</span>
              </span>
              <span
                role="img"
                aria-label="Connected"
                className="size-2 shrink-0 rounded-full bg-green-600 group-hover:hidden group-focus-within:hidden"
              />
            </button>
            <button
              type="button"
              aria-label={`Disconnect from ${title}`}
              title="Disconnect"
              onClick={() => onDisconnect(session.id)}
              className="mr-1 hidden size-7 shrink-0 items-center justify-center rounded-full text-(--muted) group-hover:flex group-focus-within:flex hover:bg-(--hover) hover:text-(--danger)"
            >
              <PowerIcon size={14} />
            </button>
          </div>
        ))}
      </nav>

      {idle.length > 0 && (
        <>
          <h2 className="mx-2 mt-4 mb-1.5 text-[11px] font-semibold tracking-wider text-(--muted) uppercase">
            Saved servers
          </h2>
          <ul className="flex min-h-0 flex-col gap-0.5 overflow-y-auto">
            {idle.map((server) => (
              <li key={server.id}>
                <button
                  type="button"
                  title={`Connect to ${server.name || server.host}`}
                  disabled={server.id === connectingId}
                  onClick={() => onConnectTo(server.id)}
                  className="flex w-full items-center gap-2.5 rounded-[10px] p-2 text-left hover:bg-(--hover) disabled:hover:bg-transparent"
                >
                  <ServerIcon size={18} className="shrink-0 text-(--faint)" />
                  <span className="min-w-0 flex-1 truncate text-[13px]">{server.name || server.host}</span>
                  {server.id === connectingId && (
                    <span role="status" className="shrink-0 text-[11px] text-(--muted)">
                      Connecting…
                    </span>
                  )}
                </button>
              </li>
            ))}
          </ul>
        </>
      )}

      <div data-tauri-drag-region className="flex-1" />
      <button type="button" onClick={onOpenManager} className="pill glass w-full justify-center">
        <ServersIcon size={15} />
        Server manager
      </button>
    </aside>
  );
}
