import type { ReactNode } from "react";
import { THEME_LABEL, type Theme } from "../lib/theme";
import { useTheme } from "./ThemeProvider";

function Icon({ children }: { children: ReactNode }) {
  return (
    <svg
      viewBox="0 0 24 24"
      width="14"
      height="14"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {children}
    </svg>
  );
}

const ICON: Record<Theme, ReactNode> = {
  system: (
    <Icon>
      <rect x="2" y="3" width="20" height="14" rx="2" />
      <path d="M8 21h8M12 17v4" />
    </Icon>
  ),
  light: (
    <Icon>
      <circle cx="12" cy="12" r="4" />
      <path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41" />
    </Icon>
  ),
  dark: (
    <Icon>
      <path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z" />
    </Icon>
  ),
};

/** 跟随系统 / 浅色 / 深色 三选一 */
export default function ThemeSwitch() {
  const { theme, setTheme } = useTheme();
  return (
    <div className="theme-switch" role="group" aria-label="主题">
      {(Object.keys(THEME_LABEL) as Theme[]).map((t) => (
        <button
          key={t}
          className={`icon-btn theme-btn${theme === t ? " active" : ""}`}
          title={`主题：${THEME_LABEL[t]}`}
          aria-pressed={theme === t}
          onClick={() => setTheme(t)}
        >
          {ICON[t]}
        </button>
      ))}
    </div>
  );
}
