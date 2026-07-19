import { useEffect } from "react";
import { useStore } from "../state/store";

export function Toast() {
  const toast = useStore((s) => s.toast);
  const setToast = useStore((s) => s.setToast);

  // Tự ẩn sau vài giây (lỗi giữ lâu hơn). Nội dung vẫn xem lại được ở 🔔.
  useEffect(() => {
    if (!toast) return;
    const ms = toast.kind === "error" ? 9000 : 5500;
    const t = setTimeout(() => setToast(null), ms);
    return () => clearTimeout(t);
  }, [toast, setToast]);

  if (!toast) return null;
  return (
    <div className={`toast ${toast.kind}`} role="status">
      <span>{toast.text}</span>
      {toast.actions && (
        <span className="acts">
          {toast.actions.map((a) => (
            <button key={a.label} className="link" onClick={() => a.run()}>
              {a.label}
            </button>
          ))}
        </span>
      )}
      <button className="link" onClick={() => setToast(null)} aria-label="Đóng">
        ✕
      </button>
    </div>
  );
}
