import { vi } from "../i18n/vi";
import { useStore } from "../state/store";
import { tagClass } from "../lib/findings";
import { IconCheck, IconX } from "./Icon";

/** Kết quả "Kiểm tra file Map" (V2.1) — hiển thị dạng modal, có nút xuất báo cáo. */
export function MapResultModal() {
  const mapFindings = useStore((s) => s.mapFindings);
  const close = useStore((s) => s.closeMap);
  const doExport = useStore((s) => s.doExportMapReport);
  if (!mapFindings) return null;

  return (
    <div className="modal-overlay" onClick={close}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <strong>
            {vi.mapCheck.title} · {vi.mapCheck.count(mapFindings.length)}
          </strong>
          <button className="btn icon-btn" onClick={close} aria-label={vi.mapCheck.close}>
            <IconX size={18} />
          </button>
        </div>
        <div className="modal-body">
          {mapFindings.length === 0 ? (
            <div className="empty">
              <div className="check">
                <IconCheck size={40} />
              </div>
              <p className="muted">{vi.mapCheck.empty}</p>
            </div>
          ) : (
            <>
              <div className="settings-actions">
                <button className="btn btn-primary" onClick={doExport}>
                  {vi.mapCheck.export}
                </button>
              </div>
              <div className="map-list">
                {mapFindings.map((f, i) => (
                  <div key={i} className="map-row">
                    <span className={`tag ${tagClass(f.code)}`}>{vi.codes[f.code] ?? f.code}</span>
                    <span className="mono">{f.message}</span>
                  </div>
                ))}
              </div>
            </>
          )}
        </div>
      </div>
    </div>
  );
}
