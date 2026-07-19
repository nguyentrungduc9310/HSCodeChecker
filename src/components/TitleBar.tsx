import { vi } from "../i18n/vi";
import { useStore } from "../state/store";
import { NotificationCenter } from "./NotificationCenter";
import { IconFilePlus, IconMoon, IconSettings, IconShieldCheck, IconSun } from "./Icon";

export function TitleBar() {
  const reset = useStore((s) => s.reset);
  const toggleTheme = useStore((s) => s.toggleTheme);
  const theme = useStore((s) => s.theme);
  const setSettings = useStore((s) => s.setSettings);
  return (
    <div className="titlebar">
      <div className="brand">
        <span className="glyph">
          <IconShieldCheck size={17} />
        </span>
        <span className="brand-name">{vi.app}</span>
      </div>
      <div className="titlebar-actions">
        <button className="btn btn-ghost" onClick={reset}>
          <IconFilePlus size={16} />
          <span>{vi.actions.newDossier}</span>
        </button>
        <NotificationCenter />
        <button
          className="btn icon-btn"
          onClick={toggleTheme}
          title={vi.actions.theme}
          aria-label={vi.actions.theme}
        >
          {theme === "dark" ? <IconSun size={18} /> : <IconMoon size={18} />}
        </button>
        <button
          className="btn icon-btn"
          onClick={() => setSettings(true)}
          title={vi.actions.settings}
          aria-label={vi.actions.settings}
        >
          <IconSettings size={18} />
        </button>
      </div>
    </div>
  );
}
