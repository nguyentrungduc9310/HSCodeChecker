import { vi } from "../i18n/vi";
import { useStore } from "../state/store";

/** Giá trị click-to-copy (font mono). */
export function CopyValue({ text, className }: { text: string; className?: string }) {
  const setToast = useStore((s) => s.setToast);
  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setToast({ kind: "ok", text: vi.result.copied });
      setTimeout(() => setToast(null), 1400);
    } catch {
      /* clipboard không khả dụng — bỏ qua */
    }
  };
  return (
    <span
      className={`copyval mono ${className ?? ""}`}
      role="button"
      tabIndex={0}
      onClick={copy}
      onKeyDown={(e) => (e.key === "Enter" || e.key === " ") && copy()}
      title="Bấm để copy"
    >
      {text}
    </span>
  );
}
