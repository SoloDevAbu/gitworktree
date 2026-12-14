import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { listen } from "@tauri-apps/api/event";
import { call, date, type Access, type AccessRequest } from "./workspaces";
import "./access.css";
import { TimeMachine } from "./TimeMachine";
type Session = {
  access: Access | undefined;
  perform: (r: AccessRequest) => Promise<void>;
  error: string;
  pending: boolean;
};
const SessionContext = createContext<Session | null>(null);
export function AccessGate({ children }: { children: ReactNode }) {
  const [access, set] = useState<Access>(),
    [error, fail] = useState(""),
    [pending, wait] = useState(false);
  const [exporting, showExport] = useState(false);
  const seq = useRef(0);
  const perform = useCallback(async (r: AccessRequest) => {
    const n = ++seq.current;
    if (r.op !== "access") wait(true);
    try {
      const a = await call<Access>(r);
      if (seq.current === n) {
        set(a);
        fail("");
      }
    } catch (e) {
      if (seq.current === n) {
        if (r.op !== "activate") set(undefined);
        fail((e as Error)?.message || "Cannot check access. Retry.");
      }
    } finally {
      if (seq.current === n) wait(false);
    }
  }, []);
  useEffect(() => {
    const check = () => void perform({ op: "access" });
    const lock = () => {
      set(undefined);
      check();
    };
    check();
    const stop = listen("expired", lock);
    window.addEventListener("worktree-locked", lock);
    window.addEventListener("focus", check);
    document.addEventListener("visibilitychange", check);
    return () => {
      void stop.then((f) => f());
      window.removeEventListener("worktree-locked", lock);
      window.removeEventListener("focus", check);
      document.removeEventListener("visibilitychange", check);
    };
  }, [perform]);
  useEffect(() => {
    if (access?.state !== "trial") return;
    const seconds = access.end - access.observed;
    const timer = setTimeout(
      () => void perform({ op: "access" }),
      1000 * Math.max(1, seconds > 86400 ? seconds - 86400 : seconds),
    );
    return () => clearTimeout(timer);
  }, [access, perform]);
  const state = access?.state;
  return (
    <SessionContext.Provider value={{ access, error, pending, perform }}>
      {state === "trial" || state === "lifetime" ? (
        children
      ) : (
        <div
          className="shell welcome"
          data-theme={
            localStorage.getItem("worktree-style") === "japan-pixel"
              ? "japan-pixel"
              : "midnight-dunes"
          }
          data-main={
            localStorage.getItem("worktree-style") === "japan-pixel"
              ? "sunset"
              : "night"
          }
        >
          <div className="panel license">
            <h1>Worktree Pro</h1>
            {state === "welcome" && (
              <>
                <p>
                  Try every feature free for 7 days. Then $29 once, yours for
                  life.
                </p>
                <p>
                  No account or card required. Folder access is your choice.
                </p>
                <button
                  className="primary"
                  disabled={pending}
                  onClick={() => void perform({ op: "startTrial" })}
                >
                  Start 7-day trial
                </button>
              </>
            )}
            {state === "expired" && (
              <p>
                Your trial has ended. Your projects and saved versions are still
                on this device.
              </p>
            )}
            {state === "clock" && (
              <p>
                The clock moved back. Correct the date and time, then retry.
              </p>
            )}
            {state === "corrupt" && (
              <p>
                Access records are damaged. Restore your backup or enter your
                key.
              </p>
            )}
            {!state && !error ? (
              <p role="status">Checking local access…</p>
            ) : (
              <>
                <LicensePanel />
                {state !== "welcome" &&
                  (exporting ? (
                    <TimeMachine locked />
                  ) : (
                    <button onClick={() => showExport(true)}>
                      Export saved files
                    </button>
                  ))}
                <button onClick={() => void perform({ op: "access" })}>
                  Retry
                </button>
              </>
            )}
          </div>
        </div>
      )}
    </SessionContext.Provider>
  );
}
export function Reminder() {
  const a = useContext(SessionContext)?.access;
  const [hidden, hide] = useState(() => localStorage.getItem("dismissed-end"));
  if (
    a?.state !== "trial" ||
    a.end - a.observed > 86400 ||
    hidden === String(a.end)
  )
    return null;
  return (
    <div className="warning">
      Trial ends {date(a.end)}. Save your work before expiry.{" "}
      <button
        onClick={() => {
          hide(String(a.end));
          localStorage.setItem("dismissed-end", String(a.end));
        }}
      >
        Dismiss
      </button>
    </div>
  );
}
export function LicensePanel() {
  const session = useContext(SessionContext);
  if (!session) return null;
  const { access: a, pending, error, perform } = session;
  if (a?.state === "lifetime")
    return <p>Lifetime license active. •••• {a.reference}</p>;
  return (
    <div className="license">
      {a?.state === "trial" && (
        <p>
          Trial ends {date(a.end)} · {Math.ceil((a.end - a.observed) / 3600)}{" "}
          hours remaining
        </p>
      )}
      {a?.state !== "welcome" && (
        <p>Buy for $29 once · Checkout is disabled in this preview.</p>
      )}
      <details>
        <summary>Enter license key</summary>
        <form
          className="tools"
          onSubmit={(e) => {
            e.preventDefault();
            void perform({
              op: "activate",
              key: String(new FormData(e.currentTarget).get("key")),
            });
          }}
        >
          <input
            aria-label="License key"
            name="key"
            required
            autoComplete="off"
            type="password"
            maxLength={256}
          />
          <button disabled={pending}>Activate offline</button>
        </form>
      </details>
      {error && <p role="alert">{error}</p>}
      <details>
        <summary>Find my key</summary>
        <p>
          Check the original order receipt and spam folder. Request a resend
          from the seller with your order number. You don’t need to buy again.
        </p>
      </details>
    </div>
  );
}
