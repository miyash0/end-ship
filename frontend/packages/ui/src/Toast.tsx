import {
  type ReactNode,
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import { IconButton } from "./controls";

type ToastState = {
  id: number;
  kind: "success" | "error";
  message: string;
  undo?: { label: string; onClick: () => void };
  leaving: boolean;
};

type ToastApi = {
  success: (message: string, undo?: { label: string; onClick: () => void }) => void;
  error: (message: string) => void;
  dismiss: () => void;
};

const Ctx = createContext<ToastApi | null>(null);

const SUCCESS_MS = 5000;
const LEAVE_MS = 100;

/** 右下のトースト。1 つだけで、新しい知らせは前のものと置き換える。成功は 5 秒で消え、エラーは閉じるまで残る */
export function ToastProvider(props: { children: ReactNode; closeLabel: string }) {
  const [toast, setToast] = useState<ToastState | null>(null);
  const seq = useRef(0);
  const leaveTimer = useRef<ReturnType<typeof setTimeout>>(undefined);

  const dismiss = useCallback(() => {
    setToast((t) => (t && !t.leaving ? { ...t, leaving: true } : t));
    clearTimeout(leaveTimer.current);
    leaveTimer.current = setTimeout(() => setToast(null), LEAVE_MS);
  }, []);

  const show = useCallback((t: Omit<ToastState, "id" | "leaving">) => {
    clearTimeout(leaveTimer.current);
    seq.current += 1;
    setToast({ ...t, id: seq.current, leaving: false });
  }, []);

  const api = useMemo<ToastApi>(
    () => ({
      success: (message, undo) => show({ kind: "success", message, undo }),
      error: (message) => show({ kind: "error", message }),
      dismiss,
    }),
    [show, dismiss],
  );

  const id = toast?.id;
  const kind = toast?.kind;
  useEffect(() => {
    if (id === undefined || kind !== "success") return;
    const t = setTimeout(dismiss, SUCCESS_MS);
    return () => clearTimeout(t);
  }, [id, kind, dismiss]);

  useEffect(() => () => clearTimeout(leaveTimer.current), []);

  return (
    <Ctx.Provider value={api}>
      {props.children}
      <div className="toast-region">
        {toast && (
          <div
            key={toast.id}
            className={`toast toast-${toast.kind}`}
            data-leaving={toast.leaving ? "" : undefined}
            role={toast.kind === "error" ? "alert" : "status"}
          >
            <span className="toast-msg">{toast.message}</span>
            {toast.undo && (
              <button
                type="button"
                onClick={() => {
                  toast.undo?.onClick();
                  dismiss();
                }}
              >
                {toast.undo.label}
              </button>
            )}
            {toast.kind === "error" && (
              <IconButton icon="x" label={props.closeLabel} onClick={dismiss} align="end" />
            )}
          </div>
        )}
      </div>
    </Ctx.Provider>
  );
}

export function useToast(): ToastApi {
  const api = useContext(Ctx);
  if (!api) throw new Error("useToast must be used inside ToastProvider");
  return api;
}
