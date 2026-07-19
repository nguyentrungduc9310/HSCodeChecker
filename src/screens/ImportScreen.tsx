import { vi } from "../i18n/vi";
import { useStore } from "../state/store";
import type { FileInfo } from "../lib/types";
import {
  IconAlertTriangle,
  IconCheck,
  IconFileText,
  IconGrid,
  IconPlus,
  IconReceipt,
  IconSearch,
  IconX,
} from "../components/Icon";
import type { ReactNode } from "react";

function FileChip({ f }: { f: FileInfo }) {
  const remove = useStore((s) => s.removeFile);
  const sub =
    f.kind === "map" ? vi.import.mapCodes(f.rows) : vi.import.detectedOk(f.rows);
  return (
    <div className="file-chip">
      <div className="meta">
        <div className="name">{f.name}</div>
        <div className="ok">
          <IconCheck size={12} /> {sub}
        </div>
      </div>
      <button className="rm" onClick={() => remove(f.path)} title={vi.actions.remove}>
        <IconX size={15} />
      </button>
    </div>
  );
}

function Tray({
  icon,
  title,
  ext,
  tag,
  children,
  filled,
}: {
  icon: ReactNode;
  title: string;
  ext: string;
  tag: string;
  children?: ReactNode;
  filled: boolean;
}) {
  return (
    <div className={`tray ${filled ? "filled" : "missing"}`}>
      <div className="tray-head">
        <span className="tray-icon">{icon}</span>
        <span>{title}</span>
      </div>
      <div className="tray-sub">
        {ext} · {tag}
      </div>
      {children}
    </div>
  );
}

export function ImportScreen({ dragging }: { dragging: boolean }) {
  const { declarations, map, invoices, unknown } = useStore();
  const pickFiles = useStore((s) => s.pickFiles);
  const removeFile = useStore((s) => s.removeFile);
  const run = useStore((s) => s.run);
  const canRun = useStore((s) => s.canRun());
  const canCheckMap = useStore((s) => s.canCheckMap());
  const checkMap = useStore((s) => s.checkMap);
  const recent = useStore((s) => s.recent);
  const load = useStore((s) => s.loadRecentDossier);

  const missing: string[] = [];
  if (declarations.length === 0) missing.push(vi.import.declaration);
  if (!map) missing.push(vi.import.map);
  if (invoices.length === 0) missing.push(vi.import.invoice);

  return (
    <div className="container">
      <div
        className={`dropzone ${dragging ? "drag" : ""}`}
        onClick={pickFiles}
        role="button"
        tabIndex={0}
        onKeyDown={(e) => (e.key === "Enter" || e.key === " ") && pickFiles()}
      >
        <h2>{vi.import.dropHint}</h2>
        <div className="hint">{vi.import.autoDetect}</div>
      </div>

      <div className="trays">
        <Tray
          icon={<IconFileText size={19} />}
          title={vi.import.declaration}
          ext={vi.import.declExt}
          tag={vi.import.declMulti}
          filled={declarations.length > 0}
        >
          {declarations.map((f) => (
            <FileChip key={f.path} f={f} />
          ))}
        </Tray>

        <Tray
          icon={<IconGrid size={19} />}
          title={vi.import.map}
          ext={vi.import.mapExt}
          tag={vi.import.required}
          filled={!!map}
        >
          {map && <FileChip f={map} />}
          {map && (
            <button
              className="btn btn-ghost"
              style={{ fontSize: 12, padding: "6px 10px" }}
              disabled={!canCheckMap}
              onClick={checkMap}
            >
              <IconSearch size={14} /> {vi.import.checkMap}
            </button>
          )}
        </Tray>

        <Tray
          icon={<IconReceipt size={19} />}
          title={vi.import.invoice}
          ext={vi.import.invoiceExt}
          tag={vi.import.manyFiles}
          filled={invoices.length > 0}
        >
          {invoices.map((f) => (
            <FileChip key={f.path} f={f} />
          ))}
          <button
            className="btn btn-ghost"
            style={{ fontSize: 12, padding: "6px 10px" }}
            onClick={pickFiles}
          >
            <IconPlus size={14} /> {vi.actions.addInvoice}
          </button>
        </Tray>
      </div>

      {unknown.length > 0 && (
        <div className="tray tray-error" style={{ marginTop: 16 }}>
          <div className="tray-head">
            <span className="tray-icon">
              <IconAlertTriangle size={19} />
            </span>
            <span>{vi.import.unknownTray}</span>
          </div>
          {unknown.map((f) => (
            <div key={f.path} className="file-chip">
              <div className="meta">
                <div className="name">{f.name}</div>
                <div className="reason">{f.error ?? f.detail}</div>
              </div>
              <button className="rm" onClick={() => removeFile(f.path)}>
                <IconX size={15} />
              </button>
            </div>
          ))}
        </div>
      )}

      <div className="import-actions">
        <button
          className="btn btn-primary btn-lg"
          disabled={!canRun}
          onClick={run}
          title={canRun ? "" : `${vi.import.needAll} (${missing.join(", ")})`}
        >
          {vi.actions.check}
        </button>
        {!canRun && (
          <div className="muted" style={{ fontSize: 12.5 }}>
            {vi.import.needAll}
          </div>
        )}
      </div>

      {recent.length > 0 && (
        <div className="recent">
          <h3>{vi.import.recent}</h3>
          {recent.map((r) => (
            <div key={r.declPath} className="recent-item" onClick={() => load(r)}>
              <span className="mono" style={{ fontSize: 12.5 }}>
                {r.label}
              </span>
              <span className="muted" style={{ fontSize: 12 }}>
                {r.invoicePaths.length} hóa đơn
              </span>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
