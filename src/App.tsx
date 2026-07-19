import { useEffect, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";

import { TitleBar } from "./components/TitleBar";
import { Stepper } from "./components/Stepper";
import { Toast } from "./components/Toast";
import { SettingsModal } from "./components/SettingsModal";
import { MapResultModal } from "./components/MapResultModal";
import { ImportScreen } from "./screens/ImportScreen";
import { ProcessScreen } from "./screens/ProcessScreen";
import { ResultScreen } from "./screens/ResultScreen";
import { useStore } from "./state/store";
import { logEvent } from "./lib/api";

export function App() {
  const screen = useStore((s) => s.screen);
  const theme = useStore((s) => s.theme);
  const error = useStore((s) => s.error);
  const addFiles = useStore((s) => s.addFiles);
  const [dragging, setDragging] = useState(false);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
  }, [theme]);

  // Nạp danh sách suppression (V2.4) khi khởi động.
  useEffect(() => {
    void useStore.getState().loadSuppress();
  }, []);

  // Bắt lỗi frontend không lường trước → ghi nhật ký để điều tra.
  useEffect(() => {
    const onErr = (e: ErrorEvent) =>
      void logEvent("ERROR", `window.onerror: ${e.message} @ ${e.filename}:${e.lineno}`);
    const onRej = (e: PromiseRejectionEvent) =>
      void logEvent(
        "ERROR",
        `unhandledrejection: ${e.reason instanceof Error ? e.reason.message : String(e.reason)}`,
      );
    window.addEventListener("error", onErr);
    window.addEventListener("unhandledrejection", onRej);
    return () => {
      window.removeEventListener("error", onErr);
      window.removeEventListener("unhandledrejection", onRej);
    };
  }, []);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    getCurrentWebview()
      .onDragDropEvent((e) => {
        const p = e.payload;
        if (p.type === "enter" || p.type === "over") setDragging(true);
        else if (p.type === "leave") setDragging(false);
        else if (p.type === "drop") {
          setDragging(false);
          void addFiles(p.paths);
        }
      })
      .then((u) => {
        unlisten = u;
      })
      .catch(() => {
        /* ngoài môi trường Tauri (dev browser) — bỏ qua kéo-thả */
      });
    return () => unlisten?.();
  }, [addFiles]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (!(e.metaKey || e.ctrlKey)) return;
      const st = useStore.getState();
      if (e.key === "o" && st.screen === "import") {
        e.preventDefault();
        void st.pickFiles();
      } else if (e.key === "Enter" && st.screen === "import") {
        e.preventDefault();
        void st.run();
      } else if (e.key.toLowerCase() === "e" && st.screen === "result") {
        e.preventDefault();
        void st.doExport();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <div className="app">
      <TitleBar />
      <Stepper screen={screen} />
      <div className="screen">
        {screen === "import" && (
          <>
            {error && <div className="banner container">{error}</div>}
            <ImportScreen dragging={dragging} />
          </>
        )}
        {screen === "process" && <ProcessScreen />}
        {screen === "result" && <ResultScreen />}
      </div>
      <Toast />
      <SettingsModal />
      <MapResultModal />
    </div>
  );
}
