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
