// Fix Planner (SPECS §7.1, doc 06 §5): Finding → FixOp.
// Chỉ fix ô có "giá trị đúng" từ master (Map). Số liệu hóa đơn KHÔNG auto-fix.

import type { DiffSeverity, Finding } from "./types";

export type FixConfidence = "HIGH" | "MEDIUM";

export interface FixOp {
  excelRow: number;
  cell: string; // khóa trường: ma_hang / ten_hang / ma_hs / dvt
  oldValue: string;
  newValue: string;
  rule: string;
  confidence: FixConfidence;
  severity?: DiffSeverity | null;
  stt: string | null;
}

// Chỉ các lỗi so với Map (giá trị đúng = master) mới auto-fix.
const FIXABLE = ["MAP_MA_HANG", "MAP_TEN_HANG", "MAP_HS", "MAP_DVT"];
const ML_RE = /08(?:\.\d+)+/;

export const fixKey = (op: { excelRow: number; cell: string }) => `${op.excelRow}:${op.cell}`;

/** Sinh danh sách fix khả thi từ findings. */
export function planFixes(findings: Finding[]): FixOp[] {
  // Mã liệu Map đang bẩn (MAP_INTERNAL_MISMATCH) → không đề xuất fix (doc 06 §5).
  const dirty = new Set(
    findings.filter((f) => f.code === "MAP_INTERNAL_MISMATCH").map((f) => f.actual ?? ""),
  );

  const byRow = new Map<number, Finding[]>();
  for (const f of findings) {
    if (f.excel_row == null) continue;
    const a = byRow.get(f.excel_row) ?? [];
    a.push(f);
    byRow.set(f.excel_row, a);
  }

  const ops: FixOp[] = [];
  for (const [row, fs] of byRow) {
    const mlWrong = fs.find((f) => f.code === "ML_WRONG");
    const mlNotFound = fs.find((f) => f.code === "ML_NOT_FOUND" && f.confidence === "INFERRED");
    const inferred = !!mlWrong || !!mlNotFound;

    // Mã liệu hiệu lực của dòng (để kiểm tra master bẩn).
    let code = mlWrong?.expected ?? mlNotFound?.expected ?? null;
    if (!code) {
      for (const f of fs) {
        const m = (f.actual ?? f.expected ?? f.message)?.match(ML_RE);
        if (m) {
          code = m[0];
          break;
        }
      }
    }
    if (code != null && dirty.has(code)) continue; // master bẩn → bỏ qua

    const rowCells = new Set<string>(); // ô đã có fix trong dòng này (tránh xung đột)

    // Fix so với Map (giá trị đúng = master).
    for (const f of fs) {
      if (!FIXABLE.includes(f.code) || f.expected == null || f.actual == null || f.cells.length === 0) {
        continue;
      }
      ops.push({
        excelRow: row,
        cell: f.cells[0],
        oldValue: f.actual,
        newValue: f.expected,
        rule: f.code,
        confidence: inferred ? "MEDIUM" : "HIGH",
        severity: f.severity ?? null,
        stt: f.stt,
      });
      rowCells.add(f.cells[0]);
    }

    // Fix do engine tính sẵn (vd MODEL_MISSING: replace/insert) — luôn "cần xem lại" (MEDIUM).
    // Bỏ qua nếu ô đó đã có fix khác (vd MAP_TEN_HANG ghi đè cả ô ten_hang → thắng).
    for (const f of fs) {
      const fx = f.fix;
      if (!fx || rowCells.has(fx.cell)) continue;
      ops.push({
        excelRow: row,
        cell: fx.cell,
        oldValue: fx.oldValue,
        newValue: fx.newValue,
        rule: f.code,
        confidence: "MEDIUM",
        severity: null,
        stt: f.stt,
      });
      rowCells.add(fx.cell);
    }
  }
  return ops;
}
