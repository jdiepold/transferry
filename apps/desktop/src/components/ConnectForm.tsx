import { type FormEvent, type ReactNode, useEffect, useRef, useState } from "react";
import { api, type CommandError, type ConnectRequest, isCommandError, type Session } from "../lib/api";
import { ShieldIcon, WarningIcon } from "./Icons";

interface Props {
  onConnected: (session: Session) => void;
}

export function ConnectForm({ onConnected }: Props) {
  const [form, setForm] = useState<ConnectRequest>({ host: "", port: 22, username: "", password: "" });
  const [error, setError] = useState<CommandError | null>(null);
  const [connecting, setConnecting] = useState(false);

  async function connect(request: ConnectRequest) {
    setConnecting(true);
    setError(null);
    try {
      onConnected(await api.connect(request));
    } catch (caught) {
      setError(isCommandError(caught) ? caught : { kind: "other", message: String(caught) });
    } finally {
      setConnecting(false);
    }
  }

  function submit(event: FormEvent) {
    event.preventDefault();
    void connect(form);
  }

  const field = (key: keyof ConnectRequest) => ({
    value: String(form[key] ?? ""),
    onChange: (event: React.ChangeEvent<HTMLInputElement>) =>
      setForm({ ...form, [key]: key === "port" ? Number(event.target.value) : event.target.value }),
  });

  const host = form.port === 22 ? form.host : `${form.host}:${form.port}`;

  return (
    <div className="flex h-full items-center justify-center p-8">
      {/* The title bar is hidden on macOS; this strip keeps the window draggable. */}
      <div data-tauri-drag-region className="fixed inset-x-0 top-0 h-8" />

      {error?.kind === "unknown_host_key" ? (
        <UnknownHostPrompt
          host={host}
          fingerprint={error.fingerprint}
          onTrust={() => void connect({ ...form, trustedFingerprint: error.fingerprint })}
          onCancel={() => setError(null)}
        />
      ) : error?.kind === "host_key_changed" ? (
        <ChangedHostKeyPrompt
          host={host}
          error={error}
          onReplace={() => void connect({ ...form, replaceFingerprint: error.fingerprint })}
          onCancel={() => setError(null)}
        />
      ) : (
        <form
          onSubmit={submit}
          aria-labelledby="connect-title"
          className="card flex w-[372px] flex-col gap-2.5 rounded-[20px] p-[22px]"
        >
          <div className="mb-1">
            <h1 id="connect-title" className="text-[17px] font-semibold">
              Transferry
            </h1>
            <p className="text-[13px] text-(--muted)">Connect to an SFTP server.</p>
          </div>

          <div className="flex gap-2">
            <Input label="Host" className="flex-1" required autoFocus placeholder="example.com" {...field("host")} />
            <Input label="Port" className="w-[72px]" type="number" min={1} max={65535} required {...field("port")} />
          </div>
          <Input label="Username" required autoComplete="username" {...field("username")} />
          <Input label="Password" type="password" autoComplete="current-password" {...field("password")} />

          {error && (
            <p className="rounded-[10px] bg-red-500/10 p-3 text-[13px] wrap-anywhere text-(--danger)">
              {error.message}
            </p>
          )}

          <div className="mt-1.5 flex justify-end">
            <button
              type="submit"
              disabled={connecting}
              className="pill h-[30px] bg-(--accent) px-3.5 text-white hover:bg-(--accent-hover) disabled:opacity-50"
            >
              {connecting ? "Connecting…" : "Connect"}
            </button>
          </div>
        </form>
      )}
    </div>
  );
}

function PromptCard({ danger = false, children }: { danger?: boolean; children: ReactNode }) {
  return (
    <section
      aria-labelledby="prompt-title"
      className={`card flex w-[380px] flex-col gap-3 rounded-[20px] p-[22px] ${danger ? "border-red-700/35" : ""}`}
    >
      {children}
    </section>
  );
}

function UnknownHostPrompt({
  host,
  fingerprint,
  onTrust,
  onCancel,
}: {
  host: string;
  fingerprint?: string;
  onTrust: () => void;
  onCancel: () => void;
}) {
  return (
    <PromptCard>
      <ShieldIcon className="text-(--accent)" />
      <h2 id="prompt-title" className="text-[17px] font-semibold">
        First connection to this server
      </h2>
      <p className="text-[13px] leading-normal text-(--muted)">
        You have never connected to <strong className="text-(--text)">{host}</strong> before. Compare this fingerprint
        with the one your server administrator gave you before you continue.
      </p>
      <div className="rounded-[10px] bg-(--hover) px-3 py-2.5">
        <div className="mb-1 text-[11px] font-semibold text-(--muted)">Key fingerprint</div>
        <div className="font-mono text-xs break-all select-text">{fingerprint}</div>
      </div>
      <p className="text-xs text-(--muted)">
        Trusted servers are saved to ~/.ssh/known_hosts and shared with the ssh command.
      </p>
      <div className="mt-1 flex justify-end gap-2">
        <button type="button" onClick={onCancel} className="pill h-[30px] bg-(--hover) hover:bg-(--line)">
          Cancel
        </button>
        <button
          type="button"
          onClick={onTrust}
          className="pill h-[30px] bg-(--accent) text-white hover:bg-(--accent-hover)"
        >
          Trust and connect
        </button>
      </div>
    </PromptCard>
  );
}

function ChangedHostKeyPrompt({
  host,
  error,
  onReplace,
  onCancel,
}: {
  host: string;
  error: CommandError;
  onReplace: () => void;
  onCancel: () => void;
}) {
  // Cancel is the safe choice, so it gets the focus and Enter cannot replace the key by accident.
  const cancelRef = useRef<HTMLButtonElement>(null);
  useEffect(() => cancelRef.current?.focus(), []);

  return (
    <PromptCard danger>
      <WarningIcon className="text-(--danger)" />
      <h2 id="prompt-title" role="alert" className="text-[17px] font-semibold text-(--danger)">
        The server's identity has changed
      </h2>
      <p className="text-[13px] leading-normal text-(--muted)">
        <strong className="text-(--text)">{host}</strong> presents a different key than the one you trusted. This is
        expected after a server is reinstalled or a container is recreated. It can also mean someone is intercepting the
        connection.
      </p>
      <dl className="flex flex-col gap-2 rounded-[10px] bg-red-500/[0.06] px-3 py-2.5">
        <div>
          <dt className="text-[11px] font-semibold text-(--muted)">Trusted key</dt>
          <dd className="text-xs wrap-anywhere select-text">{error.trustedAt}</dd>
        </div>
        <div>
          <dt className="text-[11px] font-semibold text-(--muted)">New key fingerprint</dt>
          <dd className="font-mono text-xs break-all select-text">{error.fingerprint}</dd>
        </div>
      </dl>
      <div className="mt-1 flex justify-end gap-2">
        <button
          type="button"
          onClick={onReplace}
          className="pill h-[30px] border border-red-700/45 text-(--danger) hover:bg-red-500/10"
        >
          Replace key and connect
        </button>
        <button
          ref={cancelRef}
          type="button"
          onClick={onCancel}
          className="pill h-[30px] bg-(--accent) text-white hover:bg-(--accent-hover)"
        >
          Cancel
        </button>
      </div>
    </PromptCard>
  );
}

function Input({ label, className, ...props }: { label: string } & React.InputHTMLAttributes<HTMLInputElement>) {
  return (
    <label className={`flex flex-col gap-1 text-xs text-(--muted) ${className ?? ""}`}>
      {label}
      <input
        {...props}
        className="h-[30px] rounded-lg border border-(--line) bg-white/85 px-2.5 text-[13px] text-(--text) outline-none focus:border-(--accent) focus:ring-2 focus:ring-(--accent)/30 dark:bg-white/5"
      />
    </label>
  );
}
