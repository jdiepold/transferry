import { homeDir, join } from "@tauri-apps/api/path";
import { open as pickFile } from "@tauri-apps/plugin-dialog";
import { type FormEvent, useEffect, useRef, useState } from "react";
import {
  type AuthMethod,
  api,
  type CommandError,
  type Connection,
  type ConnectRequest,
  isCommandError,
  type SavedServer,
  type Session,
  type SshConfigHost,
} from "../lib/api";
import { ChangedHostKeyPrompt, UnknownHostPrompt } from "./HostKeyPrompts";
import { ArrowLeftIcon, PlusIcon, ServerIcon } from "./Icons";
import { isMac } from "./layout";

export const NEW_SERVER = "new";
/** Selects a host of `~/.ssh/config`, which opens as a new server filled in from it. */
const SSH_HOST = "ssh:";

/** What the system calls the place passwords are kept. */
const keychain = isMac ? "Keychain" : navigator.userAgent.includes("Windows") ? "Credential Manager" : "keyring";

interface Props {
  servers: SavedServer[];
  storageError: string | null;
  connections: Connection[];
  /** A saved server's id, `NEW_SERVER`, or an ssh config host. */
  selected: string;
  onSelect: (selected: string) => void;
  /** Set by a double-click on a saved server, here or in the sidebar. */
  connectRequest: { serverId: string } | null;
  onConnectTo: (serverId: string) => void;
  onConnectRequestHandled: () => void;
  /** Kept mounted but out of sight while the sidebar connects; `onNeedsInput` asks to be shown. */
  hidden?: boolean;
  onNeedsInput: () => void;
  onSave: (server: SavedServer) => Promise<void>;
  onRemove: (id: string) => Promise<void>;
  onConnected: (connection: Connection) => void;
  onOpen: (sessionId: number) => void;
  onDisconnect: (sessionId: number) => void;
  /** Back to the open connections, when there are any. */
  onBack?: () => void;
}

/** The start screen: saved servers on the left, the selected one on the right, ready to connect. */
export function ServerManager({
  servers,
  storageError,
  connections,
  selected,
  onSelect,
  connectRequest,
  onConnectTo,
  onConnectRequestHandled,
  hidden,
  onNeedsInput,
  onSave,
  onRemove,
  onConnected,
  onOpen,
  onDisconnect,
  onBack,
}: Props) {
  const server = servers.find((candidate) => candidate.id === selected) ?? null;
  const [sshHosts, setSshHosts] = useState<SshConfigHost[]>([]);
  useEffect(() => {
    // A config that cannot be read only means there is nothing to offer.
    api.listSshConfigHosts().then(setSshHosts, () => setSshHosts([]));
  }, []);
  // Hosts already saved under their alias are not offered again.
  const offered = sshHosts.filter((host) => !servers.some((saved) => saved.name === host.alias));
  const sshHost = selected.startsWith(SSH_HOST)
    ? sshHosts.find((host) => SSH_HOST + host.alias === selected)
    : undefined;
  const connectionOf = (id: string) => connections.find((connection) => connection.serverId === id);

  return (
    <div hidden={hidden} className="flex h-full min-w-0 flex-1 items-center justify-center px-4 pt-14 pb-4">
      {/* The title bar is hidden on macOS; this strip keeps the window draggable and clear of the window buttons. */}
      <div data-tauri-drag-region className="fixed inset-x-0 top-0 h-14" />

      <div className="card flex h-full max-h-[560px] w-full max-w-[860px] overflow-hidden rounded-[22px]">
        <aside aria-label="Saved servers" className="flex w-[250px] shrink-0 flex-col border-r border-(--line) p-3">
          <div className="mb-2 flex items-center gap-2 px-1.5">
            <div className="min-w-0 flex-1">
              <h1 className="text-[15px] font-semibold">Servers</h1>
              <p className="text-[11px] text-(--muted)">Transferry</p>
            </div>
            <button
              type="button"
              aria-label="New server"
              title="New server"
              onClick={() => onSelect(NEW_SERVER)}
              className="pill w-8 justify-center p-0 text-(--accent) hover:bg-(--hover)"
            >
              <PlusIcon />
            </button>
          </div>

          <ul className="-mx-0.5 flex min-h-0 flex-1 flex-col gap-0.5 overflow-y-auto px-0.5">
            {servers.map((candidate) => (
              <li key={candidate.id}>
                <button
                  type="button"
                  aria-current={candidate.id === selected}
                  onClick={() => onSelect(candidate.id)}
                  onDoubleClick={() => {
                    const connection = connectionOf(candidate.id);
                    if (connection) onOpen(connection.session.id);
                    else onConnectTo(candidate.id);
                  }}
                  className={`flex w-full items-center gap-2.5 rounded-[10px] p-2 text-left ${
                    candidate.id === selected ? "bg-(--accent-soft)" : "hover:bg-(--hover)"
                  }`}
                >
                  <ServerIcon size={18} className="shrink-0 text-(--accent)" />
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-[13px] font-medium">{candidate.name || candidate.host}</span>
                    <span className="block truncate text-[11px] text-(--muted)">{address(candidate)}</span>
                  </span>
                  {connectionOf(candidate.id) && (
                    <span role="img" aria-label="Connected" className="size-2 shrink-0 rounded-full bg-green-600" />
                  )}
                </button>
              </li>
            ))}
            {selected === NEW_SERVER && (
              <li className="flex items-center gap-2.5 rounded-[10px] bg-(--accent-soft) p-2 text-[13px] font-medium">
                <PlusIcon size={18} className="shrink-0 text-(--accent)" />
                New server
              </li>
            )}
            {servers.length === 0 && selected !== NEW_SERVER && (
              <li className="px-2 py-1 text-xs text-(--muted)">No saved servers yet.</li>
            )}
            {offered.length > 0 && (
              <li className="mt-3 mb-0.5 px-2 text-[11px] font-medium text-(--muted)">From ~/.ssh/config</li>
            )}
            {offered.map((host) => (
              <li key={host.alias}>
                <button
                  type="button"
                  aria-current={SSH_HOST + host.alias === selected}
                  onClick={() => onSelect(SSH_HOST + host.alias)}
                  className={`flex w-full items-center gap-2.5 rounded-[10px] p-2 text-left ${
                    SSH_HOST + host.alias === selected ? "bg-(--accent-soft)" : "hover:bg-(--hover)"
                  }`}
                >
                  <ServerIcon size={18} className="shrink-0 text-(--muted)" />
                  <span className="min-w-0 flex-1">
                    <span className="block truncate text-[13px] font-medium">{host.alias}</span>
                    <span className="block truncate text-[11px] text-(--muted)">
                      {address({
                        username: host.user ?? "",
                        host: host.hostName ?? host.alias,
                        port: host.port ?? 22,
                      }).replace(/^@/, "")}
                    </span>
                  </span>
                </button>
              </li>
            ))}
          </ul>

          {onBack && (
            <button type="button" onClick={onBack} className="pill glass mt-2 w-full justify-center">
              <ArrowLeftIcon size={14} />
              Back to files
            </button>
          )}
        </aside>

        <ServerDetails
          // A fresh form for every selection, so edits never carry over to another server.
          key={selected}
          server={server}
          template={sshHost && fromSshConfig(sshHost)}
          connection={server ? connectionOf(server.id) : undefined}
          storageError={storageError}
          connectRequest={connectRequest?.serverId === server?.id ? connectRequest : null}
          onConnectRequestHandled={onConnectRequestHandled}
          onNeedsInput={onNeedsInput}
          onSave={onSave}
          onRemove={async (id) => {
            await onRemove(id);
            onSelect(NEW_SERVER);
          }}
          onCreated={onSelect}
          onConnected={onConnected}
          onOpen={onOpen}
          onDisconnect={onDisconnect}
        />
      </div>
    </div>
  );
}

const address = (server: { username: string; host: string; port: number }) =>
  `${server.username}@${server.host}${server.port === 22 ? "" : `:${server.port}`}`;

interface Fields {
  name: string;
  host: string;
  port: number;
  username: string;
  auth: AuthMethod;
  keyFile: string;
  agentSocket: string;
}

/** A new server filled in the way `ssh <alias>` would connect. */
function fromSshConfig(host: SshConfigHost): Fields {
  return {
    name: host.alias,
    host: host.hostName ?? host.alias,
    port: host.port ?? 22,
    username: host.user ?? "",
    // Without an IdentityFile, ssh offers the agent's keys, so that is the closest match.
    auth: host.identityFile ? "keyFile" : "agent",
    keyFile: host.identityFile ?? "",
    agentSocket: host.identityAgent ?? "",
  };
}

function ServerDetails({
  server,
  template,
  connection,
  storageError,
  connectRequest,
  onConnectRequestHandled,
  onNeedsInput,
  onSave,
  onRemove,
  onCreated,
  onConnected,
  onOpen,
  onDisconnect,
}: {
  server: SavedServer | null;
  /** Prefills a new server. */
  template?: Fields;
  connection: Connection | undefined;
  storageError: string | null;
  connectRequest: { serverId: string } | null;
  onConnectRequestHandled: () => void;
  onNeedsInput: () => void;
  onSave: (server: SavedServer) => Promise<void>;
  onRemove: (id: string) => Promise<void>;
  onCreated: (id: string) => void;
  onConnected: (connection: Connection) => void;
  onOpen: (sessionId: number) => void;
  onDisconnect: (sessionId: number) => void;
}) {
  const initial: Fields = server
    ? {
        name: server.name,
        host: server.host,
        port: server.port,
        username: server.username,
        auth: server.auth ?? "password",
        keyFile: server.keyFile ?? "",
        agentSocket: server.agentSocket ?? "",
      }
    : (template ?? { name: "", host: "", port: 22, username: "", auth: "password", keyFile: "", agentSocket: "" });
  const [fields, setFields] = useState<Fields>(initial);
  // The password or the key's passphrase, whichever the picked method needs.
  const [secret, setSecret] = useState("");
  const [addToSaved, setAddToSaved] = useState(true);
  const usesKey = fields.auth === "keyFile";
  const usesAgent = fields.auth === "agent";
  const secretKind = usesKey ? "passphrase" : "password";
  const isSaved = (auth: AuthMethod) =>
    (auth === "keyFile" ? server?.passphraseSaved : auth === "password" ? server?.passwordSaved : false) ?? false;
  const secretSaved = isSaved(fields.auth);
  // Opt-in: a secret only goes to the keychain when the user asks for it.
  const [saveSecret, setSaveSecret] = useState(isSaved(initial.auth));
  const [error, setError] = useState<CommandError | null>(null);
  const [busy, setBusy] = useState(false);
  const [confirmingRemove, setConfirmingRemove] = useState(false);
  const secretInput = useRef<HTMLInputElement>(null);

  const isNew = server === null;
  const usesSavedSecret = secretSaved && saveSecret && secret === "";
  const secretChange = saveSecret && secret !== "" ? "store" : !saveSecret && secretSaved ? "forget" : null;
  const fieldsChanged =
    server !== null && (Object.keys(initial) as (keyof Fields)[]).some((key) => fields[key] !== initial[key]);
  const dirty = fieldsChanged || (server !== null && secretChange !== null);
  const complete =
    fields.host.trim() !== "" &&
    fields.username.trim() !== "" &&
    fields.port > 0 &&
    (!usesKey || fields.keyFile.trim() !== "");
  const title = fields.name.trim() || fields.host.trim();
  const toSaved = (id: string): SavedServer => ({
    id,
    name: fields.name.trim(),
    host: fields.host.trim(),
    port: fields.port,
    username: fields.username.trim(),
    auth: fields.auth,
    keyFile: fields.keyFile.trim() || undefined,
    agentSocket: fields.agentSocket.trim() || undefined,
    passwordSaved: server?.passwordSaved,
    passphraseSaved: server?.passphraseSaved,
  });

  // A missing or wrong passphrase is answered by typing it, so put the cursor there.
  useEffect(() => {
    if (error?.kind === "passphrase_required" || error?.kind === "password_required") secretInput.current?.focus();
  }, [error]);

  /** Brings the keychain in line with the checkbox, and returns the server with the flags that now hold. */
  async function applySecretChange(saved: SavedServer): Promise<SavedServer> {
    if (secretChange === "store") {
      await api.saveSecret(saved.id, secretKind, secret);
      return { ...saved, [usesKey ? "passphraseSaved" : "passwordSaved"]: true };
    }
    if (secretChange === "forget") {
      // Removes every secret of the server, so neither flag holds any longer.
      await api.forgetSecrets(saved.id);
      return { ...saved, passwordSaved: false, passphraseSaved: false };
    }
    return saved;
  }

  async function chooseKeyFile() {
    const ssh = await join(await homeDir(), ".ssh").catch(() => undefined);
    const path = await pickFile({ title: "Choose a private key", defaultPath: ssh });
    if (typeof path === "string") set("keyFile", path);
  }

  /** Resolves to whether the task went through; the form shows why it did not. */
  async function run(task: () => Promise<void>): Promise<boolean> {
    setBusy(true);
    setError(null);
    try {
      await task();
      return true;
    } catch (caught) {
      setError(isCommandError(caught) ? caught : { kind: "other", message: String(caught) });
      return false;
    } finally {
      setBusy(false);
    }
  }

  const connect = (confirmed: Pick<ConnectRequest, "trustedFingerprint" | "replaceFingerprint"> = {}) =>
    run(async () => {
      const saved = toSaved(server?.id ?? crypto.randomUUID());
      let session: Session;
      try {
        session = await api.connect({
          host: saved.host,
          port: saved.port,
          username: saved.username,
          serverId: saved.id,
          auth: fields.auth,
          ...(usesKey && { keyFile: saved.keyFile, passphrase: secret === "" ? undefined : secret }),
          ...(usesAgent && { agentSocket: saved.agentSocket }),
          ...(fields.auth === "password" && { password: usesSavedSecret ? undefined : secret }),
          ...confirmed,
        });
      } catch (caught) {
        const rejected = usesKey ? "passphrase_required" : "authentication";
        if (usesSavedSecret && isCommandError(caught) && caught.kind === rejected) {
          throw {
            ...caught,
            message: `The ${secretKind} saved in your ${keychain} was not accepted. Enter the current one.`,
          };
        }
        throw caught;
      }
      // Saved only once the details are known to work, so typos do not end up in the list.
      if (isNew ? addToSaved : dirty) {
        let next = saved;
        try {
          next = await applySecretChange(saved);
        } catch {
          // The connection works either way; the activity log says why the keychain refused.
        }
        await onSave(next);
      }
      onConnected({ session, serverId: isNew && !addToSaved ? null : saved.id, title: title || saved.host });
    });

  const save = () =>
    run(async () => {
      const saved = await applySecretChange(toSaved(server?.id ?? crypto.randomUUID()));
      await onSave(saved);
      if (isNew) onCreated(saved.id);
    });

  // The agent needs nothing typed. A key file may need no passphrase, and when it does, the error puts the cursor in
  // its field. Without a saved password there is nothing to connect with yet; the password field has the focus instead.
  const canConnectRightAway = (usesAgent || usesKey || usesSavedSecret) && !connection;
  const handledRequest = useRef<{ serverId: string } | null>(null);
  useEffect(() => {
    // The ref keeps React's development double-run of effects from connecting twice.
    if (!connectRequest || connectRequest === handledRequest.current) return;
    handledRequest.current = connectRequest;
    onConnectRequestHandled();
    if (canConnectRightAway && complete && !busy) {
      void connect().then((connected) => connected || onNeedsInput());
    } else {
      onNeedsInput();
    }
  });

  function submit(event: FormEvent) {
    event.preventDefault();
    if (connection) onOpen(connection.session.id);
    else void connect();
  }

  const set = <K extends keyof Fields>(key: K, value: Fields[K]) =>
    setFields((current) => ({ ...current, [key]: value }));
  function setAuth(auth: AuthMethod) {
    set("auth", auth);
    setSecret("");
    setSaveSecret(isSaved(auth));
    setError(null);
  }
  const host = fields.port === 22 ? fields.host : `${fields.host}:${fields.port}`;
  const asksAboutHostKey = error?.kind === "unknown_host_key" || error?.kind === "host_key_changed";
  const shownError = (asksAboutHostKey ? null : error?.message) ?? storageError;

  return (
    <form onSubmit={submit} aria-labelledby="server-title" className="flex min-w-0 flex-1 flex-col">
      {/* Only the fields scroll, so Connect stays in reach on a small window. */}
      <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-6 pb-3">
        <div className="mb-1">
          <h2 id="server-title" className="truncate text-[17px] font-semibold">
            {isNew ? "New server" : title || "Unnamed server"}
          </h2>
          <p className="text-[13px] text-(--muted)">
            {connection
              ? "Connected."
              : template
                ? "From ~/.ssh/config. Save it to keep it."
                : isNew
                  ? "Connect to an SFTP server."
                  : "SFTP server."}
          </p>
        </div>

        <Input
          label="Name"
          placeholder={fields.host || "Optional"}
          value={fields.name}
          onChange={(event) => set("name", event.target.value)}
        />
        <div className="flex gap-2">
          <Input
            label="Host"
            className="flex-1"
            required
            autoFocus={isNew}
            placeholder="example.com"
            value={fields.host}
            onChange={(event) => set("host", event.target.value)}
          />
          <Input
            label="Port"
            className="w-[80px]"
            type="number"
            min={1}
            max={65535}
            required
            value={String(fields.port)}
            onChange={(event) => set("port", Number(event.target.value))}
          />
        </div>
        <Input
          label="Username"
          required
          autoComplete="username"
          value={fields.username}
          onChange={(event) => set("username", event.target.value)}
        />
        {!connection && (
          <>
            <fieldset className="flex flex-col gap-1">
              <legend className="mb-1 text-xs text-(--muted)">Sign in with</legend>
              <div className="flex w-fit rounded-lg bg-(--hover) p-0.5 text-[13px]">
                {(
                  [
                    ["password", "Password"],
                    ["keyFile", "Key file"],
                    ["agent", "SSH agent"],
                  ] as const
                ).map(([method, label]) => (
                  <label
                    key={method}
                    className={`cursor-default rounded-md px-3 py-0.5 has-focus-visible:ring-2 has-focus-visible:ring-(--accent)/30 ${
                      fields.auth === method ? "bg-white shadow-sm dark:bg-white/15" : ""
                    }`}
                  >
                    <input
                      type="radio"
                      name="auth"
                      value={method}
                      checked={fields.auth === method}
                      onChange={() => setAuth(method)}
                      className="sr-only"
                    />
                    {label}
                  </label>
                ))}
              </div>
            </fieldset>
            {usesKey && (
              <div className="flex items-end gap-2">
                <Input
                  label="Key file"
                  className="flex-1"
                  required
                  spellCheck={false}
                  placeholder="~/.ssh/id_ed25519"
                  value={fields.keyFile}
                  onChange={(event) => set("keyFile", event.target.value)}
                />
                <button
                  type="button"
                  onClick={() => void chooseKeyFile()}
                  className="pill h-[30px] bg-(--hover) hover:bg-(--line)"
                >
                  Choose…
                </button>
              </div>
            )}
            {usesAgent ? (
              <Input
                label="Agent socket"
                spellCheck={false}
                placeholder="From ~/.ssh/config, else SSH_AUTH_SOCK"
                hint="Only needed for an agent in a password manager, e.g. ~/.bitwarden-ssh-agent.sock for Bitwarden."
                value={fields.agentSocket}
                onChange={(event) => set("agentSocket", event.target.value)}
              />
            ) : (
              <Input
                ref={secretInput}
                label={usesKey ? "Passphrase" : "Password"}
                type="password"
                autoComplete={usesKey ? "off" : "current-password"}
                autoFocus={!isNew && !usesKey && !secretSaved}
                placeholder={
                  secretSaved && saveSecret ? `Saved in ${keychain}` : usesKey ? "Only if the key has one" : undefined
                }
                hint={
                  secretSaved && saveSecret
                    ? `Leave empty to use the saved ${secretKind}, or type a new one to replace it.`
                    : undefined
                }
                value={secret}
                onChange={(event) => setSecret(event.target.value)}
              />
            )}
          </>
        )}
        {isNew && (
          <label className="flex items-center gap-2 text-[13px]">
            <input type="checkbox" checked={addToSaved} onChange={(event) => setAddToSaved(event.target.checked)} />
            Add to saved servers
          </label>
        )}
        {!connection && !usesAgent && (!isNew || addToSaved) && (
          <label className="flex items-center gap-2 text-[13px]">
            <input type="checkbox" checked={saveSecret} onChange={(event) => setSaveSecret(event.target.checked)} />
            Save {secretKind} in {keychain}
          </label>
        )}
      </div>

      {shownError && (
        <p
          role="alert"
          className="mx-6 mt-3 rounded-[10px] bg-red-500/10 p-3 text-[13px] wrap-anywhere text-(--danger)"
        >
          {shownError}
        </p>
      )}

      <div className="flex items-center gap-2 px-6 pt-3 pb-6">
        {server &&
          (confirmingRemove ? (
            <>
              <button
                type="button"
                onClick={() => void run(() => onRemove(server.id))}
                className="pill h-[30px] border border-red-700/45 text-(--danger) hover:bg-red-500/10"
              >
                Remove “{title}”
              </button>
              <button
                type="button"
                onClick={() => setConfirmingRemove(false)}
                className="pill h-[30px] hover:bg-(--hover)"
              >
                Keep
              </button>
            </>
          ) : (
            <button
              type="button"
              disabled={connection !== undefined}
              title={connection ? "Disconnect before removing this server" : undefined}
              onClick={() => setConfirmingRemove(true)}
              className="pill h-[30px] text-(--danger) hover:bg-red-500/10 disabled:opacity-40"
            >
              Remove
            </button>
          ))}
        <span className="flex-1" />
        {(isNew || dirty) && (
          <button
            type="button"
            disabled={busy || !complete}
            onClick={() => void save()}
            className="pill h-[30px] bg-(--hover) hover:bg-(--line) disabled:opacity-50"
          >
            Save
          </button>
        )}
        {connection ? (
          <>
            <button
              type="button"
              onClick={() => onDisconnect(connection.session.id)}
              className="pill h-[30px] bg-(--hover) hover:bg-(--line)"
            >
              Disconnect
            </button>
            <button type="submit" className="pill h-[30px] bg-(--accent) px-3.5 text-white hover:bg-(--accent-hover)">
              Open
            </button>
          </>
        ) : (
          <button
            type="submit"
            disabled={busy || !complete}
            className="pill h-[30px] bg-(--accent) px-3.5 text-white hover:bg-(--accent-hover) disabled:opacity-50"
          >
            {busy ? "Connecting…" : "Connect"}
          </button>
        )}
      </div>

      {error?.kind === "unknown_host_key" && (
        <UnknownHostPrompt
          host={host}
          fingerprint={error.fingerprint}
          onTrust={() => void connect({ trustedFingerprint: error.fingerprint })}
          onCancel={() => setError(null)}
        />
      )}
      {error?.kind === "host_key_changed" && (
        <ChangedHostKeyPrompt
          host={host}
          error={error}
          onReplace={() => void connect({ replaceFingerprint: error.fingerprint })}
          onCancel={() => setError(null)}
        />
      )}
    </form>
  );
}

function Input({
  label,
  hint,
  className,
  ...props
}: { label: string; hint?: string; ref?: React.Ref<HTMLInputElement> } & React.InputHTMLAttributes<HTMLInputElement>) {
  return (
    <label className={`flex flex-col gap-1 text-xs text-(--muted) ${className ?? ""}`}>
      {label}
      <input
        {...props}
        className="h-[30px] rounded-lg border border-(--line) bg-white/85 px-2.5 text-[13px] text-(--text) outline-none focus:border-(--accent) focus:ring-2 focus:ring-(--accent)/30 dark:bg-white/5"
      />
      {hint && <span className="text-[11px] text-(--faint)">{hint}</span>}
    </label>
  );
}
