import { useCallback, useEffect, useState } from "react";
import { revealItemInDir } from "@tauri-apps/plugin-opener";

import { clearLog, listHistory, logPath, readLog } from "../lib/api";
import { vi } from "../i18n/vi";
import { useStore } from "../state/store";
import { IconX } from "./Icon";

export function SettingsModal() {
  const open = useStore((s) => s.settingsOpen);
  const setSettings = useStore((s) => s.setSettings);
  const theme = useStore((s) => s.theme);
  const toggleTheme = useStore((s) => s.toggleTheme);
  const suppressItems = useStore((s) => s.suppressItems);
  const unsuppress = useStore((s) => s.unsuppress);

  const [log, setLog] = useState("");
  const [path, setPath] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [history, setHistory] = useState<Record<string, unknown>[]>([]);

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      setLog(await readLog(500));
      setPath(await logPath());
      setHistory(await listHistory(20));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    if (open) void refresh();
  }, [open, refresh]);

  if (!open) return null;
  return (
    <div className="modal-overlay" onClick={() => setSettings(false)}>
      <div className="modal" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <strong>{vi.settings.title}</strong>
          <button className="btn icon-btn" onClick={() => setSettings(false)} aria-label="Đóng">
            <IconX size={18} />
          </button>
        </div>
        <div className="modal-body">
          <section className="settings-sec">
            <h4>{vi.settings.appearance}</h4>
            <button className="btn" onClick={toggleTheme}>
              {theme === "dark" ? vi.settings.light : vi.settings.dark}
            </button>
          </section>

          <section className="settings-sec">
            <h4>{vi.settings.logs}</h4>
            <p className="muted small">{vi.settings.logsHint}</p>
            {path && <div className="mono small path">{path}</div>}
            <div className="settings-actions">
              <button className="btn" onClick={() => void refresh()} disabled={loading}>
                {vi.settings.reload}
              </button>
              <button className="btn" onClick={() => path && void revealItemInDir(path)} disabled={!path}>
                {vi.settings.openFolder}
              </button>
              <button
                className="btn"
                onClick={async () => {
                  await clearLog();
                  await refresh();
                }}
              >
                {vi.settings.clear}
              </button>
            </div>
            <pre className="log-view">{log || vi.settings.empty}</pre>
          </section>

          <section className="settings-sec">
            <h4>{vi.settings.suppress}</h4>
            <p className="muted small">{vi.settings.suppressHint}</p>
            {suppressItems.length === 0 ? (
              <p className="muted small">{vi.settings.suppressEmpty}</p>
            ) : (
              <div className="map-list">
                {suppressItems.map((k, i) => (
                  <div key={i} className="map-row">
                    <span className="tag">{k.code}</span>
                    <span className="mono" style={{ flex: 1 }}>
                      {k.maLieu} · {k.actual}
                    </span>
                    <button className="link" onClick={() => void unsuppress(k)}>
                      {vi.actions.unsuppress}
                    </button>
                  </div>
                ))}
              </div>
            )}
          </section>

          <section className="settings-sec">
            <h4>{vi.settings.history}</h4>
            {history.length === 0 ? (
              <p className="muted small">{vi.settings.historyEmpty}</p>
            ) : (
              <div className="map-list">
                {history.map((h, i) => (
                  <div key={i} className="map-row">
                    <span className="muted small">{String(h.timestamp ?? "")}</span>
                    <span className="mono small" style={{ flex: 1 }}>
                      {String(h.label ?? "")}
                    </span>
                    <span className="small">
                      {String(h.attentionTotal ?? 0)} cần chú ý · {String(h.declCount ?? 0)} tờ khai
                    </span>
                  </div>
                ))}
              </div>
            )}
          </section>

          <section className="settings-sec">
            <h4>{vi.settings.about}</h4>
            <p className="muted small">HS Code Checker · v0.1.0</p>
          </section>
        </div>
      </div>
    </div>
  );
}
