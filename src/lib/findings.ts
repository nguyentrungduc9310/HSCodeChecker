import { DOSSIER_WARN_CODES, INV_CODES, MAP_CODES, MODEL_CODES, type Finding } from "./types";
import type { FilterKey } from "../state/store";

/** Tiền không bao giờ được ẩn (suppress). */
const MONEY_CODES = ["INV_QTY", "INV_PRICE", "INV_AMOUNT"];

/** Khóa suppress cho một finding: mã liệu | code | giá trị hiện tại. */
export function suppressKeyString(f: Finding): string {
  return `${extractMl([f])}|${f.code}|${f.actual ?? ""}`;
}

export function isSuppressed(f: Finding, set: Set<string>): boolean {
  if (MONEY_CODES.includes(f.code)) return false;
  return set.has(suppressKeyString(f));
}

export interface RowGroup {
  excelRow: number;
  stt: string;
  maLieu: string;
  findings: Finding[];
}

const ML_RE = /08(?:\.\d+)+/;

export function extractMl(fs: Finding[]): string {
  for (const f of fs) {
    for (const v of [f.actual, f.expected, f.message]) {
      const m = v?.match(ML_RE);
      if (m) return m[0];
    }
  }
  return "—";
}

/** Gom finding cần chú ý theo dòng Excel (bỏ INFO + cấp hồ sơ). */
export function groupAttention(findings: Finding[]): RowGroup[] {
  const map = new Map<number, Finding[]>();
  for (const f of findings) {
    if (f.excel_row == null || f.confidence === "INFO" || f.code === "MAP_INTERNAL_DUP") {
      continue;
    }
    const arr = map.get(f.excel_row) ?? [];
    arr.push(f);
    map.set(f.excel_row, arr);
  }
  return [...map.entries()]
    .sort((a, b) => a[0] - b[0])
    .map(([excelRow, fs]) => ({
      excelRow,
      stt: fs[0].stt ?? String(excelRow),
      maLieu: extractMl(fs),
      findings: fs,
    }));
}

export function rowMatchesFilter(g: RowGroup, filter: FilterKey): boolean {
  if (filter === "all") return true;
  const codes = g.findings.map((f) => f.code);
  if (filter === "map") return codes.some((c) => MAP_CODES.includes(c));
  if (filter === "invoice") return codes.some((c) => INV_CODES.includes(c));
  if (filter === "model") return codes.some((c) => MODEL_CODES.includes(c));
  return false;
}

export function tagClass(code: string): string {
  if (code === "ML_WRONG") return "mlwrong";
  if (MAP_CODES.includes(code)) return "map";
  if (INV_CODES.includes(code)) return "inv";
  if (MODEL_CODES.includes(code)) return "model";
  return "";
}

/** Cảnh báo cấp hồ sơ (Map bẩn) — hiển thị banner riêng. */
export function dossierWarnings(findings: Finding[]): Finding[] {
  return findings.filter((f) => DOSSIER_WARN_CODES.includes(f.code));
}

export function sourceLabel(code: string): string {
  if (code.startsWith("MODEL")) return "Hóa đơn (Model)";
  if (code.startsWith("INV") || code.startsWith("MATCH") || code === "DECL_MATH") return "Hóa đơn";
  return "Map";
}

export function unclaimed(findings: Finding[]): Finding[] {
  return findings.filter((f) => f.code === "INV_UNCLAIMED");
}

/** Hạng ưu tiên hiển thị: 0 = có "khác nội dung" (nghiêm trọng) lên đầu. */
export function rowSeverityRank(g: RowGroup): number {
  if (g.findings.some((f) => f.severity === "KHAC_NOI_DUNG")) return 0;
  if (g.findings.some((f) => f.severity === "TYPO_KYTU")) return 1;
  return 2;
}
