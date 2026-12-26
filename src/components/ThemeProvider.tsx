import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { loadTheme, saveTheme, type ResolvedTheme, type Theme } from "../lib/theme";

const DARK_QUERY = "(prefers-color-scheme: dark)";
const systemTheme = (): ResolvedTheme =>
  window.matchMedia(DARK_QUERY).matches ? "dark" : "light";

interface ThemeContextValue {
  /** 用户偏好 */
  theme: Theme;
  /** 实际呈现的外观 */
  resolvedTheme: ResolvedTheme;
  setTheme: (theme: Theme) => void;
}

const ThemeContext = createContext<ThemeContextValue | null>(null);

export function ThemeProvider({ children }: { children: ReactNode }) {
  const [theme, setThemeState] = useState<Theme>(loadTheme);
  const [system, setSystem] = useState<ResolvedTheme>(systemTheme);

  // 跟随系统外观的变化
  useEffect(() => {
    const mq = window.matchMedia(DARK_QUERY);
    const onChange = (e: MediaQueryListEvent) =>
      setSystem(e.matches ? "dark" : "light");
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, []);

  const resolvedTheme: ResolvedTheme = theme === "system" ? system : theme;

  // 写到 <html data-theme>，由 CSS 变量切换配色；窗口标题栏同步。
  // 首帧之前 index.html 的内联脚本已按同一规则设过，这里负责后续变化
  useEffect(() => {
    document.documentElement.dataset.theme = resolvedTheme;
    if (isTauri()) {
      // 跟随系统时传 null；失败只影响标题栏配色，不影响页面
      getCurrentWindow()
        .setTheme(theme === "system" ? null : theme)
        .catch(() => {});
    }
  }, [theme, resolvedTheme]);

  const setTheme = useCallback((next: Theme) => {
    setThemeState(next);
    saveTheme(next);
  }, []);

  const value = useMemo(
    () => ({ theme, resolvedTheme, setTheme }),
    [theme, resolvedTheme, setTheme],
  );

  return <ThemeContext.Provider value={value}>{children}</ThemeContext.Provider>;
}

export function useTheme(): ThemeContextValue {
  const ctx = useContext(ThemeContext);
  if (!ctx) throw new Error("useTheme 必须在 ThemeProvider 内使用");
  return ctx;
}
