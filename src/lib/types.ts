// Kiểu dữ liệu khớp với serialize từ Rust engine (SPECS §2.4).

export type FileKind = "declaration" | "map" | "invoice" | "unknown";

export type Confidence = "EXACT" | "INFERRED" | "HEURISTIC" | "INFO";

export type DiffSeverity = "TYPO_KYTU" | "KHAC_NOI_DUNG";

export interface FileInfo {
  path: string;
  name: string;
  kind: FileKind;
  rows: number;
  detail: string;
  error: string | null;
}

export type FixKind = "REPLACE" | "INSERT";

/** Đề xuất sửa do engine tính sẵn (vd MODEL_MISSING). Frontend dùng lại. */
export interface FixSuggestion {
  cell: string;
  oldValue: string;
  newValue: string;
  kind: FixKind;
}

export interface Finding {
  stt: string | null;
  excel_row: number | null;
  code: string;
  message: string;
  cells: string[];
  confidence: Confidence;
  expected: string | null;
  actual: string | null;
  severity?: DiffSeverity | null;
  fix?: FixSuggestion | null;
}

export interface SuppressKey {
  maLieu: string;
  code: string;
  actual: string;
}

export interface LotDeclaration {
  path: string;
  findings: Finding[];
  decl_rows: number;
  attention_rows: number;
  ok_rows: number;
}

export interface LotOutcome {
  declarations: LotDeclaration[];
  lot_findings: Finding[];
  map_count: number;
  map_dups: number;
  invoice_count: number;
  info_count: number;
}

export interface CheckOutcome {
  findings: Finding[];
  decl_rows: number;
  attention_rows: number;
  ok_rows: number;
  info_count: number;
  map_count: number;
  map_dups: number;
  invoice_count: number;
}

export interface Progress {
  step: number;
  total: number;
  label: string;
}

// Nhóm loại lỗi cho filter chips.
export const MAP_CODES = ["MAP_MA_HANG", "MAP_TEN_HANG", "MAP_HS", "MAP_DVT", "ML_NOT_FOUND", "ML_WRONG", "ML_PARSE_FAIL"];
export const INV_CODES = ["INV_QTY", "INV_UNIT", "INV_PRICE", "INV_AMOUNT", "INV_NO_MATCH", "INV_AMBIGUOUS", "MATCH_UNCERTAIN", "INV_MATH", "DECL_MATH"];
export const MODEL_CODES = ["MODEL_MISSING"];
export const INFO_CODES = ["INV_UNCLAIMED"];
// Cảnh báo cấp hồ sơ (không gắn dòng) — hiển thị ở banner riêng.
export const DOSSIER_WARN_CODES = ["MAP_INTERNAL_DUP", "MAP_INTERNAL_MISMATCH"];
