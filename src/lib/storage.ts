// 草稿与通过记录都放 localStorage，够用且零依赖

const draftKey = (problemId: string, lang: string) =>
  `algo:draft:${problemId}:${lang}`;

export function loadDraft(problemId: string, lang: string): string | null {
  return localStorage.getItem(draftKey(problemId, lang));
}

export function saveDraft(problemId: string, lang: string, code: string) {
  localStorage.setItem(draftKey(problemId, lang), code);
}

const PASSED_KEY = "algo:passed";

export function loadPassed(): Set<string> {
  try {
    const raw = localStorage.getItem(PASSED_KEY);
    return new Set(raw ? (JSON.parse(raw) as string[]) : []);
  } catch {
    return new Set();
  }
}

export function savePassed(passed: Set<string>) {
  localStorage.setItem(PASSED_KEY, JSON.stringify([...passed]));
}

export function markPassed(problemId: string): Set<string> {
  const passed = loadPassed();
  passed.add(problemId);
  savePassed(passed);
  return passed;
}

/** 读取数值类型的界面偏好（如面板尺寸），缺省返回 fallback */
export function loadNum(key: string, fallback: number): number {
  const v = Number(localStorage.getItem(key));
  return Number.isFinite(v) && v > 0 ? v : fallback;
}

export function saveNum(key: string, value: number) {
  localStorage.setItem(key, String(value));
}

export function loadBool(key: string, fallback: boolean): boolean {
  const raw = localStorage.getItem(key);
  return raw === null ? fallback : raw === "1";
}

export function saveBool(key: string, value: boolean) {
  localStorage.setItem(key, value ? "1" : "0");
}

/** 读取字符串类型的界面偏好，缺省返回 fallback */
export function loadText(key: string, fallback: string): string {
  return localStorage.getItem(key) ?? fallback;
}

export function saveText(key: string, value: string) {
  localStorage.setItem(key, value);
}
