import { loadText, saveText } from "./storage";

/** 主题偏好：system 表示跟随系统外观（默认） */
export type Theme = "system" | "light" | "dark";

/** 实际呈现的外观（system 已按系统解析） */
export type ResolvedTheme = "light" | "dark";

/** 键名与 index.html 的首帧脚本共用，改动需同步 */
const THEME_KEY = "algo:ui.theme";

export const THEME_LABEL: Record<Theme, string> = {
  system: "跟随系统",
  light: "浅色",
  dark: "深色",
};

export function loadTheme(): Theme {
  const saved = loadText(THEME_KEY, "system");
  return saved === "light" || saved === "dark" ? saved : "system";
}

export function saveTheme(theme: Theme) {
  saveText(THEME_KEY, theme);
}
