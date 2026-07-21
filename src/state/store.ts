import { create } from "zustand";
import { open, save } from "@tauri-apps/plugin-dialog";
import { openPath, revealItemInDir } from "@tauri-apps/plugin-opener";

import {
  addSuppress,
  cancelCheck,
  checkMapFile,
  exportFinal,
  exportFixed,
  exportLotReport,
  exportMapReport,
  exportResult,
  listSuppress,
  logEvent,
  onProgress,
  recordFeedback,
  recordRun,
  removeSuppress,
  runLot,
  validateFiles,
} from "../lib/api";
import type {
  CheckOutcome,
  FileInfo,
  Finding,
  LotOutcome,
  Progress,
  SuppressKey,
} from "../lib/types";
import type { FixOp } from "../lib/fixplan";
import { extractMl } from "../lib/findings";
import { vi } from "../i18n/vi";

const suppressSet = (items: SuppressKey[]) =>
  new Set(items.map((k) => `${k.maLieu}|${k.code}|${k.actual}`));

export type Screen = "import" | "process" | "result";
export type FilterKey = "all" | "map" | "invoice" | "model" | "unclaimed";
export type Theme = "light" | "dark";

export interface ToastAction {
  label: string;
  run: () => void;
}
export interface Toast {
  kind: "ok" | "error";
  text: string;
  actions?: ToastAction[];
}

/** Một mục trong "trung tâm thông báo" (lưu lại để xem lại sau). */
export interface NotifItem {
  id: number;
  kind: "ok" | "error";
  text: string;
  actions?: ToastAction[];
  ts: number;
  read: boolean;
}

let notifSeq = 0;

export interface RecentDossier {
  label: string;
  declPath: string;
  mapPath: string;
  invoicePaths: string[];
}

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

const dirOf = (p: string) => p.replace(/[/\\][^/\\]*$/, "");
const baseNoExt = (p: string) => (p.split(/[/\\]/).pop() ?? p).replace(/\.[^.]+$/, "");

function loadRecent(): RecentDossier[] {
  try {
    return JSON.parse(localStorage.getItem("recent") ?? "[]");
  } catch {
    return [];
  }
}
function initialTheme(): Theme {
  const saved = localStorage.getItem("theme");
  if (saved === "light" || saved === "dark") return saved;
  return window.matchMedia?.("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

/** Dựng "view" CheckOutcome cho tờ khai thứ `idx` của lô (ResultScreen dùng chung). */
function deriveOutcome(lot: LotOutcome, idx: number): CheckOutcome {
  const d = lot.declarations[idx];
  const base = {
    info_count: lot.info_count,
    map_count: lot.map_count,
    map_dups: lot.map_dups,
    invoice_count: lot.invoice_count,
  };
  if (!d) return { findings: lot.lot_findings, decl_rows: 0, attention_rows: 0, ok_rows: 0, ...base };
  return {
    findings: [...d.findings, ...lot.lot_findings],
    decl_rows: d.decl_rows,
    attention_rows: d.attention_rows,
    ok_rows: d.ok_rows,
    ...base,
  };
}

interface State {
  screen: Screen;
  declarations: FileInfo[];
  map?: FileInfo;
  invoices: FileInfo[];
  unknown: FileInfo[];
  validating: boolean;
  progress: Progress | null;
  outcome: CheckOutcome | null;
  lotOutcome: LotOutcome | null;
  activeDecl: number;
  mapFindings: Finding[] | null;
  durationMs: number | null;
  error: string | null;
  filter: FilterKey;
  showOk: boolean;
  toast: Toast | null;
  notifications: NotifItem[];
  theme: Theme;
  recent: RecentDossier[];
  selectedFixes: Set<string>;
  settingsOpen: boolean;
  suppressKeys: Set<string>;
  suppressItems: SuppressKey[];

  addFiles: (paths: string[]) => Promise<void>;
  pickFiles: () => Promise<void>;
  removeFile: (path: string) => void;
  canRun: () => boolean;
  canCheckMap: () => boolean;
  run: () => Promise<void>;
  checkMap: () => Promise<void>;
  closeMap: () => void;
  setActiveDecl: (i: number) => void;
  cancel: () => Promise<void>;
  doExport: () => Promise<void>;
  doExportLotReport: () => Promise<void>;
  doExportMapReport: () => Promise<void>;
  reset: () => void;
  loadRecentDossier: (d: RecentDossier) => Promise<void>;
  setFilter: (f: FilterKey) => void;
  toggleOk: () => void;
  toggleTheme: () => void;
  setToast: (t: Toast | null) => void;
  pushNotif: (kind: "ok" | "error", text: string, actions?: ToastAction[]) => void;
  markNotifsRead: () => void;
  clearNotifs: () => void;
  setSettings: (open: boolean) => void;
  loadSuppress: () => Promise<void>;
  suppressFinding: (f: Finding) => Promise<void>;
  reportWrong: (f: Finding) => void;
  unsuppress: (key: SuppressKey) => Promise<void>;
  toggleFixes: (keys: string[]) => void;
  setSelectedFixes: (keys: string[]) => void;
  doExportFixed: (ops: FixOp[]) => Promise<void>;
  doExportFinal: (ops: FixOp[]) => Promise<void>;
}

export const useStore = create<State>((set, get) => ({
  screen: "import",
  declarations: [],
  invoices: [],
  unknown: [],
  validating: false,
  progress: null,
  outcome: null,
  lotOutcome: null,
  activeDecl: 0,
  mapFindings: null,
  durationMs: null,
  error: null,
  filter: "all",
  showOk: false,
  toast: null,
  notifications: [],
  theme: initialTheme(),
  recent: loadRecent(),
  selectedFixes: new Set<string>(),
  settingsOpen: false,
  suppressKeys: new Set<string>(),
  suppressItems: [],

  addFiles: async (paths) => {
    const known = new Set([
      ...get().declarations.map((f) => f.path),
      get().map?.path,
      ...get().invoices.map((f) => f.path),
      ...get().unknown.map((f) => f.path),
    ]);
    const fresh = paths.filter((p) => !known.has(p));
    if (fresh.length === 0) return;
    set({ validating: true });
    try {
      const infos = await validateFiles(fresh);
      set((s) => {
        const declarations = [...s.declarations];
        let map = s.map;
        const invoices = [...s.invoices];
        const unknown = [...s.unknown];
        for (const info of infos) {
          if (info.error || info.kind === "unknown") unknown.push(info);
          else if (info.kind === "declaration") declarations.push(info);
          else if (info.kind === "map") map = info;
          else if (info.kind === "invoice") invoices.push(info);
        }
        return { declarations, map, invoices, unknown };
      });
    } finally {
      set({ validating: false });
    }
  },

  pickFiles: async () => {
    const first = get().declarations[0]?.path;
    const defaultPath = first && dirOf(first);
    const selected = await open({
      multiple: true,
      directory: false,
      defaultPath: defaultPath || undefined,
      filters: [{ name: "Chứng từ", extensions: ["xls", "xlsx", "pdf"] }],
    });
    if (!selected) return;
    const paths = Array.isArray(selected) ? selected : [selected];
    await get().addFiles(paths);
  },

  removeFile: (path) =>
    set((s) => ({
      declarations: s.declarations.filter((f) => f.path !== path),
      map: s.map?.path === path ? undefined : s.map,
      invoices: s.invoices.filter((f) => f.path !== path),
      unknown: s.unknown.filter((f) => f.path !== path),
    })),

  canRun: () => {
    const s = get();
    return s.declarations.length > 0 && !!s.map && s.invoices.length > 0 && !s.validating;
  },
  canCheckMap: () => {
    const s = get();
    return !!s.map && !s.validating;
  },

  run: async () => {
    const s = get();
    if (!s.canRun()) return;
    const decls = s.declarations;
    const map = s.map!;
    const invoices = s.invoices;
    set({ screen: "process", progress: null, error: null });

    const unlisten = await onProgress((p: Progress) => set({ progress: p }));
    const started = performance.now();
    try {
      const lot = await runLot(
        decls.map((f) => f.path),
        map.path,
        invoices.map((f) => f.path),
      );
      const elapsed = performance.now() - started;
      set({ durationMs: Math.round(elapsed) });
      if (elapsed < 600) await sleep(600 - elapsed);

      const rec: RecentDossier = {
        label: decls.length > 1 ? `Lô ${decls.length} tờ khai` : decls[0].name,
        declPath: decls[0].path,
        mapPath: map.path,
        invoicePaths: invoices.map((f) => f.path),
      };
      const recent = [rec, ...get().recent.filter((r) => r.declPath !== rec.declPath)].slice(0, 5);
      localStorage.setItem("recent", JSON.stringify(recent));

      set({
        lotOutcome: lot,
        activeDecl: 0,
        outcome: deriveOutcome(lot, 0),
        screen: "result",
        filter: "all",
        recent,
        selectedFixes: new Set(),
      });

      // V2.8: lưu tóm tắt vào lịch sử.
      void recordRun({
        timestamp: new Date().toISOString(),
        label: rec.label,
        declCount: lot.declarations.length,
        attentionTotal: lot.declarations.reduce((s, d) => s + d.attention_rows, 0),
        invoiceCount: lot.invoice_count,
        lotIssues: lot.lot_findings.length,
      });
    } catch (e) {
      const text = e instanceof Error ? e.message : String(e);
      set({ screen: "import", error: text });
      get().pushNotif("error", text);
    } finally {
      unlisten();
    }
  },

  setActiveDecl: (i) => {
    const lot = get().lotOutcome;
    if (!lot || i < 0 || i >= lot.declarations.length) return;
    set({ activeDecl: i, outcome: deriveOutcome(lot, i), filter: "all", selectedFixes: new Set() });
  },

  checkMap: async () => {
    const s = get();
    if (!s.canCheckMap()) return;
    try {
      const findings = await checkMapFile(s.map!.path);
      set({ mapFindings: findings });
    } catch (e) {
      const text = e instanceof Error ? e.message : String(e);
      get().pushNotif("error", `${vi.result.exportError}: ${text}`);
    }
  },
  closeMap: () => set({ mapFindings: null }),

  cancel: async () => {
    await cancelCheck();
    set({ screen: "import", progress: null });
  },

  doExport: async () => {
    const s = get();
    const d = s.lotOutcome?.declarations[s.activeDecl];
    if (!d) return;
    const target = await save({
      defaultPath: `${dirOf(d.path)}/${baseNoExt(d.path)}_ra_soat.xlsx`,
      filters: [{ name: "Excel", extensions: ["xlsx"] }],
    });
    if (!target) return;
    try {
      const outPath = await exportResult(target, d.path, d.findings);
      get().pushNotif("ok", vi.result.exported, fileActions(outPath, get));
    } catch (e) {
      const text = e instanceof Error ? e.message : String(e);
      get().pushNotif("error", `${vi.result.exportError}: ${text}`);
    }
  },

  doExportLotReport: async () => {
    const s = get();
    if (!s.lotOutcome) return;
    const dir = s.declarations[0] ? dirOf(s.declarations[0].path) : ".";
    const target = await save({
      defaultPath: `${dir}/bao_cao_lo.xlsx`,
      filters: [{ name: "Excel", extensions: ["xlsx"] }],
    });
    if (!target) return;
    try {
      const outPath = await exportLotReport(target);
      get().pushNotif("ok", vi.result.exportedLot, fileActions(outPath, get));
    } catch (e) {
      const text = e instanceof Error ? e.message : String(e);
      get().pushNotif("error", `${vi.result.exportError}: ${text}`);
    }
  },

  doExportMapReport: async () => {
    const s = get();
    if (!s.mapFindings || !s.map) return;
    const target = await save({
      defaultPath: `${dirOf(s.map.path)}/${baseNoExt(s.map.path)}_health.xlsx`,
      filters: [{ name: "Excel", extensions: ["xlsx"] }],
    });
    if (!target) return;
    try {
      const outPath = await exportMapReport(target);
      get().pushNotif("ok", vi.result.exportedMap, fileActions(outPath, get));
    } catch (e) {
      const text = e instanceof Error ? e.message : String(e);
      get().pushNotif("error", `${vi.result.exportError}: ${text}`);
    }
  },

  reset: () =>
    set({
      screen: "import",
      declarations: [],
      map: undefined,
      invoices: [],
      unknown: [],
      outcome: null,
      lotOutcome: null,
      activeDecl: 0,
      mapFindings: null,
      error: null,
      progress: null,
      filter: "all",
      showOk: false,
      selectedFixes: new Set(),
    }),

  loadRecentDossier: async (d) => {
    get().reset();
    await get().addFiles([d.declPath, d.mapPath, ...d.invoicePaths]);
  },

  toggleFixes: (keys) =>
    set((s) => {
      const next = new Set(s.selectedFixes);
      const allIn = keys.every((k) => next.has(k));
      for (const k of keys) {
        if (allIn) next.delete(k);
        else next.add(k);
      }
      return { selectedFixes: next };
    }),
  setSelectedFixes: (keys) => set({ selectedFixes: new Set(keys) }),

  doExportFixed: async (ops) => {
    const s = get();
    const d = s.lotOutcome?.declarations[s.activeDecl];
    if (!d || ops.length === 0) return;
    const target = await save({
      defaultPath: `${dirOf(d.path)}/${baseNoExt(d.path)}_da_sua.xlsx`,
      filters: [{ name: "Excel", extensions: ["xlsx"] }],
    });
    if (!target) return;
    try {
      const outPath = await exportFixed(target, d.path, d.findings, ops, new Date().toISOString());
      get().pushNotif("ok", `${vi.result.exportedFixed} (${ops.length})`, fileActions(outPath, get));
    } catch (e) {
      const text = e instanceof Error ? e.message : String(e);
      get().pushNotif("error", `${vi.result.exportError}: ${text}`);
    }
  },

  doExportFinal: async (ops) => {
    const s = get();
    const d = s.lotOutcome?.declarations[s.activeDecl];
    if (!d) return;
    const target = await save({
      defaultPath: `${dirOf(d.path)}/${baseNoExt(d.path)}_ban_nop.xlsx`,
      filters: [{ name: "Excel", extensions: ["xlsx"] }],
    });
    if (!target) return;
    try {
      const outPath = await exportFinal(target, d.path, d.findings, ops, new Date().toISOString());
      get().pushNotif("ok", vi.result.exportedFinal, fileActions(outPath, get));
    } catch (e) {
      const text = e instanceof Error ? e.message : String(e);
      get().pushNotif("error", `${vi.result.exportError}: ${text}`);
    }
  },

  setFilter: (filter) => set({ filter }),
  toggleOk: () => set((s) => ({ showOk: !s.showOk })),
  toggleTheme: () =>
    set((s) => {
      const theme: Theme = s.theme === "dark" ? "light" : "dark";
      localStorage.setItem("theme", theme);
      return { theme };
    }),
  setToast: (toast) => set({ toast }),
  pushNotif: (kind, text, actions) =>
    set((s) => {
      const item: NotifItem = {
        id: ++notifSeq,
        kind,
        text,
        actions,
        ts: Date.now(),
        read: false,
      };
      return { notifications: [item, ...s.notifications].slice(0, 30), toast: { kind, text, actions } };
    }),
  markNotifsRead: () =>
    set((s) => ({ notifications: s.notifications.map((n) => ({ ...n, read: true })) })),
  clearNotifs: () => set({ notifications: [] }),
  setSettings: (settingsOpen) => set({ settingsOpen }),

  loadSuppress: async () => {
    try {
      const items = await listSuppress();
      set({ suppressItems: items, suppressKeys: suppressSet(items) });
    } catch {
      /* chưa sẵn sàng — bỏ qua */
    }
  },
  suppressFinding: async (f) => {
    const key: SuppressKey = { maLieu: extractMl([f]), code: f.code, actual: f.actual ?? "" };
    await addSuppress(key);
    await get().loadSuppress();
  },
  unsuppress: async (key) => {
    await removeSuppress(key);
    await get().loadSuppress();
  },
  reportWrong: (f) => {
    void recordFeedback({
      timestamp: new Date().toISOString(),
      stt: f.stt,
      code: f.code,
      actual: f.actual,
      expected: f.expected,
      action: "wrong",
    });
    get().setToast({ kind: "ok", text: vi.result.reported });
    setTimeout(() => get().setToast(null), 1600);
  },
}));

/** Hành động mở file/thư mục cho toast + notification — bắt lỗi (không nuốt im lặng). */
function fileActions(p: string, get: () => State): ToastAction[] {
  const onErr = (e: unknown) => {
    const m = `${vi.result.openError}: ${e instanceof Error ? e.message : e}`;
    get().pushNotif("error", m);
    void logEvent("ERROR", m);
  };
  return [
    { label: vi.actions.openFile, run: () => void openPath(p).catch(onErr) },
    { label: vi.actions.openFolder, run: () => void revealItemInDir(p).catch(onErr) },
  ];
}
