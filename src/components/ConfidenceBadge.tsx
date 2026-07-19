import { vi } from "../i18n/vi";
import type { Confidence } from "../lib/types";

export function ConfidenceBadge({ c }: { c: Confidence }) {
  return (
    <span className={`badge ${c}`} title={vi.confidence[c]}>
      {vi.confidence[c] ?? c}
    </span>
  );
}
