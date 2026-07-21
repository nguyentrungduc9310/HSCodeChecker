import { useMemo, useState } from "react";

import { vi } from "../i18n/vi";
import { useStore, type FilterKey } from "../state/store";
import type { Finding } from "../lib/types";
import {
  dossierWarnings,
  groupAttention,
  isSuppressed,
  rowMatchesFilter,
  rowSeverityRank,
  sourceLabel,
  tagClass,
  unclaimed,
  type RowGroup,
} from "../lib/findings";
import { ConfidenceBadge } from "../components/ConfidenceBadge";
import { CopyValue } from "../components/CopyValue";
import { InlineDiff } from "../components/InlineDiff";
import { IconCheck } from "../components/Icon";
import { fixKey, planFixes, type FixConfidence, type FixOp } from "../lib/fixplan";

const MONEY = ["INV_QTY", "INV_PRICE", "INV_AMOUNT"];

function FindingDetail({ f }: { f: Finding }) {
  const suppressFinding = useStore((s) => s.suppressFinding);
  const reportWrong = useStore((s) => s.reportWrong);
  return (
    <div style={{ padding: "8px 0", borderTop: "1px dashed var(--border)" }}>
      <div style={{ display: "flex", gap: 8, alignItems: "center", marginBottom: 4, flexWrap: "wrap" }}>
        <span className={`tag ${tagClass(f.code)}`}>{vi.codes[f.code] ?? f.code}</span>
        <ConfidenceBadge c={f.confidence} />
        <span className="muted" style={{ fontSize: 12 }}>
          {vi.result.source}: {sourceLabel(f.code)}
        </span>
        <span style={{ flex: 1 }} />
        <button className="link" onClick={() => reportWrong(f)}>
          {vi.actions.reportWrong}
        </button>
        {!MONEY.includes(f.code) && (
          <button className="link" onClick={() => void suppressFinding(f)}>
            {vi.actions.suppress}
          </button>
        )}
      </div>
      {f.actual != null && f.expected != null ? (
        <InlineDiff actual={f.actual} expected={f.expected} />
      ) : (
        <div className="mono" style={{ fontSize: 12.5, color: "var(--ink-muted)" }}>
          {f.message}
        </div>
      )}
    </div>
  );
}

function Row({
  g,
  fixConf,
  checked,
  onToggle,
}: {
  g: RowGroup;
  fixConf: FixConfidence | null;
  checked: boolean;
  onToggle: () => void;
}) {
  const [open, setOpen] = useState(false);
  const primary = g.findings.find((f) => f.actual != null && f.expected != null);
  return (
    <div className={`trow flag ${checked ? "fix-sel" : ""}`} onClick={() => setOpen((o) => !o)}>
      <span className="mono" style={{ display: "flex", alignItems: "center", gap: 6 }}>
        {fixConf && (
          <input
            type="checkbox"
            checked={checked}
            onClick={(e) => e.stopPropagation()}
            onChange={onToggle}
            title={vi.result.fixable}
          />
        )}
        {g.stt}
      </span>
      <span className="mono" style={{ fontSize: 12.5 }}>
        {g.maLieu}
      </span>
      <span className="prob">
        {fixConf && (
          <span className={`tag ${fixConf === "HIGH" ? "map" : "model"}`}>
            {vi.result.fixable} · {fixConf === "HIGH" ? vi.result.fixConfHigh : vi.result.fixConfMaybe}
          </span>
        )}
        {g.findings.map((f, i) => (
          <span key={i} className={`tag ${tagClass(f.code)}`}>
            {vi.codes[f.code] ?? f.code}
            {f.severity && (
              <span className={`sev sev-${f.severity === "KHAC_NOI_DUNG" ? "bad" : "typo"}`}>
                {vi.severity[f.severity]}
              </span>
            )}
          </span>
        ))}
      </span>
      <span
        className="mono"
        style={{ fontSize: 12.5, overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}
      >
        {primary ? (
          <>
            <CopyValue text={primary.actual!} /> → <CopyValue text={primary.expected!} />
          </>
        ) : (
          <span className="muted">{g.findings[0].message.slice(0, 60)}</span>
        )}
      </span>
      {open && (
        <div className="expand" onClick={(e) => e.stopPropagation()}>
          {g.findings.map((f, i) => (
            <FindingDetail key={i} f={f} />
          ))}
        </div>
      )}
    </div>
  );
}

export function ResultScreen() {
  const outcome = useStore((s) => s.outcome);
  const durationMs = useStore((s) => s.durationMs);
  const filter = useStore((s) => s.filter);
  const setFilter = useStore((s) => s.setFilter);
  const doExport = useStore((s) => s.doExport);
  const rerun = useStore((s) => s.run);
  const lotOutcome = useStore((s) => s.lotOutcome);
  const activeDecl = useStore((s) => s.activeDecl);
  const setActiveDecl = useStore((s) => s.setActiveDecl);
  const doExportLotReport = useStore((s) => s.doExportLotReport);
  const selectedFixes = useStore((s) => s.selectedFixes);
  const toggleFixes = useStore((s) => s.toggleFixes);
  const setSelectedFixes = useStore((s) => s.setSelectedFixes);
  const doExportFixed = useStore((s) => s.doExportFixed);
  const doExportFinal = useStore((s) => s.doExportFinal);

  const suppressKeys = useStore((s) => s.suppressKeys);
  const visible = useMemo(
    () => (outcome ? outcome.findings.filter((f) => !isSuppressed(f, suppressKeys)) : []),
    [outcome, suppressKeys],
  );
  const rows = useMemo(() => groupAttention(visible), [visible]);
  const unclaimedList = useMemo(() => unclaimed(visible), [visible]);
  const warnings = useMemo(() => dossierWarnings(visible), [visible]);
  const fixPlan = useMemo(() => planFixes(visible), [visible]);
  const fixByRow = useMemo(() => {
    const m = new Map<number, FixOp[]>();
    for (const op of fixPlan) {
      const a = m.get(op.excelRow) ?? [];
      a.push(op);
      m.set(op.excelRow, a);
    }
    return m;
  }, [fixPlan]);

  if (!outcome) return null;

  const counts: Record<FilterKey, number> = {
    all: rows.length,
    map: rows.filter((r) => rowMatchesFilter(r, "map")).length,
    invoice: rows.filter((r) => rowMatchesFilter(r, "invoice")).length,
    model: rows.filter((r) => rowMatchesFilter(r, "model")).length,
    unclaimed: unclaimedList.length,
  };

  const filtered =
    filter === "unclaimed"
      ? []
      : rows
          .filter((r) => rowMatchesFilter(r, filter))
          .sort((a, b) => rowSeverityRank(a) - rowSeverityRank(b) || a.excelRow - b.excelRow);
  const secs = durationMs != null ? (durationMs / 1000).toFixed(1) : null;
  const isEmpty = rows.length === 0;
  const selectedOps = fixPlan.filter((op) => selectedFixes.has(fixKey(op)));

  const chips: { key: FilterKey; label: string }[] = [
    { key: "all", label: vi.result.filters.all },
    { key: "map", label: vi.result.filters.map },
    { key: "invoice", label: vi.result.filters.invoice },
    { key: "model", label: vi.result.filters.model },
    { key: "unclaimed", label: vi.result.filters.unclaimed },
  ];

  const isLot = !!lotOutcome && lotOutcome.declarations.length > 1;

  return (
    <div className="container">
      {isLot && (
        <div className="decl-tabs">
          {lotOutcome!.declarations.map((d, i) => {
            const name = d.path.split(/[/\\]/).pop() ?? d.path;
            return (
              <button
                key={d.path}
                className={`decl-tab ${i === activeDecl ? "active" : ""}`}
                onClick={() => setActiveDecl(i)}
                title={name}
              >
                {name}
                {d.attention_rows > 0 && <span className="tab-badge">{d.attention_rows}</span>}
              </button>
            );
          })}
        </div>
      )}
      <div className="summary">
        <span className="big">{vi.result.summary(outcome.decl_rows)}</span>
        <span className="pill ok">
          <span className="dot" />
          {vi.result.ok(outcome.ok_rows)}
        </span>
        <span className="pill warn">
          <span className="dot" />
          {vi.result.attention(outcome.attention_rows)}
        </span>
        <span className="spacer" />
        {secs && <span className="muted">⏱ {secs}s</span>}
      </div>

      {warnings.length > 0 && (
        <div className="warn-box">
          <strong>⚠ Cảnh báo file Map (master):</strong>
          <ul>
            {warnings.map((w, i) => (
              <li key={i}>{w.message}</li>
            ))}
          </ul>
        </div>
      )}

      <div className="chips">
        {chips.map((c) => (
          <button
            key={c.key}
            className={`chip ${filter === c.key ? "active" : ""}`}
            onClick={() => setFilter(c.key)}
          >
            {c.label}
            <span className="count">{counts[c.key]}</span>
          </button>
        ))}
      </div>

      {isEmpty && filter !== "unclaimed" ? (
        <div className="empty">
          <div className="check">
            <IconCheck size={40} />
          </div>
          <h2>{vi.result.empty}</h2>
          <p className="muted">{vi.result.emptySub}</p>
        </div>
      ) : filter === "unclaimed" ? (
        <div className="table">
          <div className="trow head">
            <span>{vi.result.filters.unclaimed}</span>
            <span />
            <span />
            <span />
          </div>
          {unclaimedList.length === 0 ? (
            <div className="trow">
              <span className="muted" style={{ gridColumn: "1 / -1" }}>
                Không có hàng chưa khai.
              </span>
            </div>
          ) : (
            unclaimedList.map((f, i) => (
              <div key={i} className="trow">
                <span className="mono" style={{ gridColumn: "1 / -1", fontSize: 12.5 }}>
                  {f.message}
                </span>
              </div>
            ))
          )}
        </div>
      ) : (
        <div className="table">
          <div className="trow head">
            <span>{vi.result.table.stt}</span>
            <span>{vi.result.table.maLieu}</span>
            <span>{vi.result.table.problem}</span>
            <span>{vi.result.table.nowVsRight}</span>
          </div>
          {filtered.map((g) => {
            const ops = fixByRow.get(g.excelRow) ?? [];
            const keys = ops.map(fixKey);
            const conf: FixConfidence | null =
              ops.length === 0 ? null : ops.some((o) => o.confidence === "MEDIUM") ? "MEDIUM" : "HIGH";
            const checked = keys.length > 0 && keys.every((k) => selectedFixes.has(k));
            return (
              <Row
                key={g.excelRow}
                g={g}
                fixConf={conf}
                checked={checked}
                onToggle={() => toggleFixes(keys)}
              />
            );
          })}
        </div>
      )}

      {unclaimedList.length > 0 && filter !== "unclaimed" && (
        <details className="panel">
          <summary>▸ {vi.result.unclaimedPanel(unclaimedList.length)}</summary>
          <div className="panel-body">
            {unclaimedList.map((f, i) => (
              <div key={i} className="unclaimed-row mono">
                {f.message}
              </div>
            ))}
          </div>
        </details>
      )}

      <div className="result-actions">
        {fixPlan.length > 0 && (
          <>
            <span className="muted" style={{ marginRight: "auto", fontSize: 12.5 }}>
              {vi.result.fixSelected(selectedOps.length)}
            </span>
            <button className="btn" onClick={() => setSelectedFixes(fixPlan.map(fixKey))}>
              {vi.actions.selectAllFixable}
            </button>
            {fixPlan.some((o) => o.confidence === "HIGH") &&
              fixPlan.some((o) => o.confidence === "MEDIUM") && (
                <button
                  className="btn"
                  onClick={() =>
                    setSelectedFixes(fixPlan.filter((o) => o.confidence === "HIGH").map(fixKey))
                  }
                >
                  {vi.actions.selectHighOnly}
                </button>
              )}
            {selectedOps.length > 0 && (
              <button className="btn btn-ghost" onClick={() => setSelectedFixes([])}>
                {vi.actions.clearFixSel}
              </button>
            )}
            <button
              className="btn btn-primary"
              disabled={selectedOps.length === 0}
              onClick={() => doExportFixed(selectedOps)}
            >
              {vi.actions.applyFixes}
            </button>
            <button
              className="btn"
              disabled={selectedOps.length === 0}
              onClick={() => doExportFinal(selectedOps)}
              title="File pristine để nộp (không màu, không cột chú thích)"
            >
              {vi.actions.exportFinal}
            </button>
          </>
        )}
        {isLot && (
          <button className="btn" onClick={doExportLotReport}>
            {vi.result.lotReport}
          </button>
        )}
        <button className="btn" onClick={rerun}>
          {vi.actions.recheck}
        </button>
        <button className={fixPlan.length > 0 ? "btn" : "btn btn-primary"} onClick={doExport}>
          {vi.actions.export}
        </button>
      </div>
    </div>
  );
}
