import { vi } from "../i18n/vi";
import type { Screen } from "../state/store";
import { IconCheck } from "./Icon";

const ORDER: Screen[] = ["import", "process", "result"];
const LABELS = [vi.steps.pick, vi.steps.check, vi.steps.result];

export function Stepper({ screen }: { screen: Screen }) {
  const idx = ORDER.indexOf(screen);
  return (
    <div className="stepper" role="navigation" aria-label={vi.tagline}>
      <div className="stepper-inner">
        {LABELS.map((label, i) => (
          <div className="step-group" key={label}>
            <div className={`step ${i === idx ? "active" : i < idx ? "done" : ""}`}>
              <span className="dot">{i < idx ? <IconCheck size={13} /> : i + 1}</span>
              <span className="step-label">{label}</span>
            </div>
            {i < LABELS.length - 1 && <span className="step-sep" />}
          </div>
        ))}
      </div>
    </div>
  );
}
