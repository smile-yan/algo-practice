import { invoke } from "@tauri-apps/api/core";

export type Lang = "cpp" | "c" | "python";

export const LANG_LABEL: Record<Lang, string> = {
  cpp: "C++",
  c: "C",
  python: "Python 3",
};

export interface Example {
  input: string;
  output: string;
  explanation?: string;
}

export interface ProblemTest {
  input: string;
  expected: string;
  sample: boolean;
}

export interface Templates {
  cpp: string;
  c: string;
  python: string;
}

export interface Problem {
  id: string;
  title: string;
  difficulty: string;
  tags: string[];
  description: string;
  input_format: string;
  output_format: string;
  constraints: string[];
  examples: Example[];
  tests: ProblemTest[];
  time_limit_ms: number;
  memory_limit_mb: number;
  templates: Templates;
}

export interface ProblemSummary {
  id: string;
  title: string;
  difficulty: string;
  tags: string[];
}

export type CaseStatus = "AC" | "WA" | "TLE" | "RE" | "CE";

export interface CaseResult {
  index: number;
  status: CaseStatus;
  time_ms: number;
  actual: string;
  expected: string;
}

export interface JudgeReport {
  overall: CaseStatus;
  compile_error: string | null;
  cases: CaseResult[];
}

export function listProblems(): Promise<ProblemSummary[]> {
  return invoke<ProblemSummary[]>("list_problems");
}

export function getProblem(id: string): Promise<Problem> {
  return invoke<Problem>("get_problem", { id });
}

export function runProblem(
  id: string,
  lang: Lang,
  source: string,
): Promise<JudgeReport> {
  return invoke<JudgeReport>("run_problem", { id, lang, source });
}
