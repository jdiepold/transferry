import { type FormEvent, useEffect, useRef, useState } from "react";
import { api, type CommandError, type ConnectRequest, isCommandError, type Session } from "../lib/api";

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

  return (
    <div className="flex flex-1 items-center justify-center p-8">
      <form onSubmit={submit} className="w-full max-w-sm space-y-4">
        <div>
          <h1 className="text-xl font-semibold">Transferry</h1>
          <p className="text-sm text-neutral-500">Connect to an SFTP server.</p>
        </div>

        <div className="flex gap-2">
          <Input label="Host" className="flex-1" required autoFocus placeholder="example.com" {...field("host")} />
          <Input label="Port" className="w-20" type="number" min={1} max={65535} required {...field("port")} />
        </div>
        <Input label="Username" required autoComplete="username" {...field("username")} />
        <Input label="Password" type="password" autoComplete="current-password" {...field("password")} />

        {error?.kind === "unknown_host_key" ? (
          <UnknownHostPrompt
            error={error}
            onTrust={() => void connect({ ...form, trustedFingerprint: error.fingerprint })}
            onCancel={() => setError(null)}
          />
        ) : error?.kind === "host_key_changed" ? (
          <ChangedHostKeyPrompt
            host={form.host}
            error={error}
            onReplace={() => void connect({ ...form, replaceFingerprint: error.fingerprint })}
            onCancel={() => setError(null)}
          />
        ) : (
          error && (
            <p className="rounded-md bg-red-500/10 p-3 text-sm wrap-anywhere text-red-600 dark:text-red-400">
              {error.message}
            </p>
          )
        )}

        <button
          type="submit"
          disabled={connecting}
          className="w-full rounded-md bg-sky-600 px-3 py-2 text-sm font-medium text-white hover:bg-sky-700 disabled:opacity-50"
        >
          {connecting ? "Connecting…" : "Connect"}
        </button>
      </form>
    </div>
  );
}

function UnknownHostPrompt({
  error,
  onTrust,
  onCancel,
}: {
  error: CommandError;
  onTrust: () => void;
  onCancel: () => void;
}) {
  return (
    <div className="space-y-2 rounded-md bg-amber-500/10 p-3 text-sm">
      <p className="font-medium">Unknown host</p>
      <p className="text-neutral-600 dark:text-neutral-300">
        This server has never been seen before. Compare the fingerprint with the one your server administrator gave you.
      </p>
      <code className="block break-all font-mono text-xs select-text">{error.fingerprint}</code>
      <div className="flex justify-end gap-2 pt-1">
        <button type="button" onClick={onCancel} className="rounded-md px-3 py-1 hover:bg-neutral-500/10">
          Cancel
        </button>
        <button
          type="button"
          onClick={onTrust}
          className="rounded-md bg-amber-600 px-3 py-1 text-white hover:bg-amber-700"
        >
          Trust and connect
        </button>
      </div>
    </div>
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
    <div role="alert" className="space-y-2 rounded-md border border-red-500/40 bg-red-500/10 p-3 text-sm">
      <p className="font-medium text-red-700 dark:text-red-400">The server's identity has changed</p>
      <p className="text-neutral-700 dark:text-neutral-300">
        <strong>{host}</strong> presents a different key than the one you trusted. This is expected after a server is
        reinstalled or a container is recreated. It can also mean someone is intercepting the connection.
      </p>
      <dl className="space-y-1 text-xs">
        <dt className="font-medium text-neutral-600 dark:text-neutral-400">Trusted key</dt>
        <dd className="wrap-anywhere select-text">{error.trustedAt}</dd>
        <dt className="font-medium text-neutral-600 dark:text-neutral-400">New key fingerprint</dt>
        <dd className="break-all font-mono select-text">{error.fingerprint}</dd>
      </dl>
      <div className="flex justify-end gap-2 pt-1">
        <button
          type="button"
          onClick={onReplace}
          className="rounded-md border border-red-600/50 px-3 py-1 text-red-700 hover:bg-red-500/10 dark:text-red-400"
        >
          Replace key and connect
        </button>
        <button
          ref={cancelRef}
          type="button"
          onClick={onCancel}
          className="rounded-md bg-sky-600 px-3 py-1 text-white hover:bg-sky-700"
        >
          Cancel
        </button>
      </div>
    </div>
  );
}

function Input({ label, className, ...props }: { label: string } & React.InputHTMLAttributes<HTMLInputElement>) {
  return (
    <label className={`block space-y-1 text-sm ${className ?? ""}`}>
      <span className="text-neutral-600 dark:text-neutral-400">{label}</span>
      <input
        {...props}
        className="w-full rounded-md border border-neutral-300 bg-transparent px-2.5 py-1.5 outline-none focus:border-sky-500 focus:ring-2 focus:ring-sky-500/30 dark:border-neutral-700"
      />
    </label>
  );
}
