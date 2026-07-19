// Cầu nối tới Tauri backend (commands + events + plugins).

import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import type {
  CheckOutcome,
  FileInfo,
  Finding,
  LotOutcome,
  Progress,
  SuppressKey,
} from "./types";

export const validateFiles = (paths: string[]) =>
  invoke<FileInfo[]>("validate_files", { paths });

export const runCheck = (declPath: string, mapPath: string, invoicePaths: string[]) =>
  invoke<CheckOutcome>("run_check", { declPath, mapPath, invoicePaths });

export const runLot = (declPaths: string[], mapPath: string, invoicePaths: string[]) =>
  invoke<LotOutcome>("run_lot", { declPaths, mapPath, invoicePaths });

export const exportLotReport = (outPath: string) =>
  invoke<string>("export_lot_report", { outPath });

export const checkMapFile = (mapPath: string) => invoke<Finding[]>("check_map_file", { mapPath });

// --- V2.4 feedback/suppression ---
export const listSuppress = () => invoke<SuppressKey[]>("list_suppress");
export const addSuppress = (key: SuppressKey) => invoke("add_suppress", { key });
export const removeSuppress = (key: SuppressKey) => invoke("remove_suppress", { key });
export const recordFeedback = (entry: Record<string, unknown>) =>
  invoke("record_feedback", { entry }).catch(() => {});

// --- V2.8 history ---
export const recordRun = (entry: Record<string, unknown>) =>
  invoke("record_run", { entry }).catch(() => {});
export const listHistory = (max = 50) =>
  invoke<Record<string, unknown>[]>("list_history", { max });

export const exportMapReport = (outPath: string) =>
  invoke<string>("export_map_report", { outPath });

export const cancelCheck = () => invoke("cancel_check");

export const exportResult = (outPath: string, declPath: string, findings: Finding[]) =>
  invoke<string>("export_result", { outPath, declPath, findings });

export const exportFixed = (
  outPath: string,
  declPath: string,
  findings: Finding[],
  fixes: unknown[],
  timestamp: string,
) => invoke<string>("export_fixed", { outPath, declPath, findings, fixes, timestamp });

export const exportFinal = (
  outPath: string,
  declPath: string,
  findings: Finding[],
  fixes: unknown[],
  timestamp: string,
) => invoke<string>("export_final", { outPath, declPath, findings, fixes, timestamp });

// --- Nhật ký lỗi (Settings) ---
export const readLog = (maxLines = 400) => invoke<string>("read_log", { maxLines });
export const clearLog = () => invoke("clear_log");
export const logPath = () => invoke<string | null>("log_path");
export const logEvent = (level: "ERROR" | "WARN" | "INFO", message: string) =>
  invoke("log_event", { level, message }).catch(() => {});

export const onProgress = (cb: (p: Progress) => void): Promise<UnlistenFn> =>
  listen<Progress>("check://progress", (e) => cb(e.payload));

/** Đăng ký kéo-thả file vào cửa sổ. Trả unlisten. */
export const onFileDrop = (cb: (paths: string[]) => void): Promise<UnlistenFn> =>
  getCurrentWebview().onDragDropEvent((e) => {
    if (e.payload.type === "drop") cb(e.payload.paths);
  });
