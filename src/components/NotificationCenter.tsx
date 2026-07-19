import { useEffect, useRef, useState } from "react";

import { vi } from "../i18n/vi";
import { useStore } from "../state/store";
import { IconBell } from "./Icon";

function timeAgo(ts: number): string {
  const s = Math.floor((Date.now() - ts) / 1000);
  if (s < 60) return vi.notif.justNow;
  const m = Math.floor(s / 60);
  if (m < 60) return vi.notif.minsAgo(m);
  return vi.notif.hoursAgo(Math.floor(m / 60));
}

/** Trung tâm thông báo kiểu Teams: chuông + badge chưa đọc + panel lịch sử. */
export function NotificationCenter() {
  const notifications = useStore((s) => s.notifications);
  const markRead = useStore((s) => s.markNotifsRead);
  const clear = useStore((s) => s.clearNotifs);
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  const unread = notifications.filter((n) => !n.read).length;

  useEffect(() => {
    if (!open) return;
    markRead();
    const onDoc = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    };
    document.addEventListener("mousedown", onDoc);
    return () => document.removeEventListener("mousedown", onDoc);
  }, [open, markRead]);

  return (
    <div className="notif-wrap" ref={ref}>
      <button
        className="btn icon-btn"
        onClick={() => setOpen((o) => !o)}
        title={vi.notif.open}
        aria-label={vi.notif.open}
      >
        <IconBell size={18} />
        {unread > 0 && <span className="notif-badge">{unread}</span>}
      </button>
      {open && (
        <div className="notif-panel">
          <div className="notif-head">
            <strong>{vi.notif.title}</strong>
            {notifications.length > 0 && (
              <button className="link" onClick={clear}>
                {vi.notif.clear}
              </button>
            )}
          </div>
          {notifications.length === 0 ? (
            <div className="notif-empty">{vi.notif.empty}</div>
          ) : (
            notifications.map((n) => (
              <div key={n.id} className={`notif-item ${n.kind}`}>
                <div className="notif-text">{n.text}</div>
                <div className="notif-meta">
                  <span className="muted">{timeAgo(n.ts)}</span>
                  {n.actions && (
                    <span className="notif-acts">
                      {n.actions.map((a) => (
                        <button key={a.label} className="link" onClick={() => a.run()}>
                          {a.label}
                        </button>
                      ))}
                    </span>
                  )}
                </div>
              </div>
            ))
          )}
        </div>
      )}
    </div>
  );
}
