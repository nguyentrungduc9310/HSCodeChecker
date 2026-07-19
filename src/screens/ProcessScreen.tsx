import { vi } from "../i18n/vi";
import { useStore } from "../state/store";

export function ProcessScreen() {
  const progress = useStore((s) => s.progress);
  const cancel = useStore((s) => s.cancel);
  const pct = progress ? Math.round((progress.step / progress.total) * 100) : 8;

  return (
    <div className="process">
      <div className="scan" aria-hidden>
        <span className="card3" />
        <span className="card3" />
        <span className="card3" />
        <span className="beam" />
      </div>
      <div className="progressbar">
        <span style={{ width: `${pct}%` }} />
      </div>
      <div className="label">{progress?.label ?? vi.process.running}</div>
      <button className="btn" onClick={cancel}>
        {vi.actions.cancel}
      </button>
    </div>
  );
}
