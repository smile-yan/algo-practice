import { useEffect, useMemo, useRef, useState } from "react";
import {
  LANG_LABEL,
  runProblem,
  type JudgeReport,
  type Lang,
  type Problem,
} from "../lib/api";
import { renderMarkdown } from "../lib/markdown";
import { loadDraft, loadNum, saveDraft, saveNum } from "../lib/storage";
import CodeEditor from "./CodeEditor";
import ResizeHandle from "./ResizeHandle";
import TestResults from "./TestResults";

const DESC_W_KEY = "algo:ui.descW";
const RESULTS_H_KEY = "algo:ui.resultsH";
const DESC_MIN = 280;
const EDITOR_MIN = 320;
const RESULTS_MIN = 90;
const EDITOR_BOX_MIN = 180;

interface Props {
  problem: Problem;
  onPassed: (id: string) => void;
}

export default function ProblemView({ problem, onPassed }: Props) {
  const [lang, setLang] = useState<Lang>(() => {
    return (localStorage.getItem("algo:lang") as Lang) || "cpp";
  });
  const [code, setCode] = useState<string>(() => {
    return loadDraft(problem.id, lang) ?? problem.templates[lang];
  });
  const [running, setRunning] = useState(false);
  const [report, setReport] = useState<JudgeReport | null>(null);
  const [error, setError] = useState<string | null>(null);

  const [descW, setDescW] = useState(() => loadNum(DESC_W_KEY, 480));
  const [resultsH, setResultsH] = useState(() => loadNum(RESULTS_H_KEY, 220));
  const bodyRef = useRef<HTMLDivElement>(null);
  const editorPaneRef = useRef<HTMLElement>(null);

  // 窗口缩放（含页面缩放）时重新钳制题面宽度与结果区高度，
  // 避免拖拽产生的大尺寸在容器变小后把编辑器挤没
  useEffect(() => {
    const body = bodyRef.current;
    const pane = editorPaneRef.current;
    if (!body || !pane) return;
    const clamp = () => {
      setDescW((w) => Math.min(w, Math.max(DESC_MIN, body.clientWidth - EDITOR_MIN)));
      setResultsH((h) =>
        Math.min(h, Math.max(RESULTS_MIN, pane.clientHeight - EDITOR_BOX_MIN)),
      );
    };
    clamp();
    const ro = new ResizeObserver(clamp);
    ro.observe(body);
    ro.observe(pane);
    return () => ro.disconnect();
  }, []);

  // 切换语言：有草稿读草稿，没有则回退到模板。
  // 在渲染阶段同步换掉代码，让以新语言重新挂载的编辑器（见下方 key）一开始就是对应代码
  const [prevLang, setPrevLang] = useState(lang);
  if (lang !== prevLang) {
    setPrevLang(lang);
    setCode(loadDraft(problem.id, lang) ?? problem.templates[lang]);
    setReport(null);
    setError(null);
  }

  const descriptionHtml = useMemo(
    () => renderMarkdown(problem.description),
    [problem.description],
  );

  function switchLang(next: Lang) {
    setLang(next);
    localStorage.setItem("algo:lang", next);
  }

  function handleChange(value: string) {
    setCode(value);
    saveDraft(problem.id, lang, value);
  }

  function resetToTemplate() {
    setCode(problem.templates[lang]);
    saveDraft(problem.id, lang, problem.templates[lang]);
  }

  async function handleRun() {
    setRunning(true);
    setError(null);
    setReport(null);
    try {
      const result = await runProblem(problem.id, lang, code);
      setReport(result);
      if (result.overall === "AC") {
        onPassed(problem.id);
      }
    } catch (e) {
      setError(String(e));
    } finally {
      setRunning(false);
    }
  }

  return (
    <div className="problem-view">
      <header className="problem-header">
        <h1>{problem.title}</h1>
        <span className="diff-badge">{problem.difficulty}</span>
        {problem.tags.map((t) => (
          <span key={t} className="tag">
            {t}
          </span>
        ))}
        <span className="limit-hint">
          时间限制 {problem.time_limit_ms} ms · 内存限制 {problem.memory_limit_mb} MB
        </span>
      </header>

      <div className="problem-body" ref={bodyRef}>
        <section className="description-pane" style={{ width: descW }}>
          <div
            className="markdown"
            dangerouslySetInnerHTML={{ __html: descriptionHtml }}
          />

          <h3>输入格式</h3>
          <p>{problem.input_format}</p>
          <h3>输出格式</h3>
          <p>{problem.output_format}</p>

          {problem.constraints.length > 0 && (
            <>
              <h3>数据范围</h3>
              <ul>
                {problem.constraints.map((c, i) => (
                  <li key={i}>{c}</li>
                ))}
              </ul>
            </>
          )}

          {problem.examples.map((ex, i) => (
            <div key={i} className="example">
              <h3>样例 {i + 1}</h3>
              <div className="io-pair">
                <div>
                  <div className="io-label">输入</div>
                  <pre>{ex.input}</pre>
                </div>
                <div>
                  <div className="io-label">输出</div>
                  <pre>{ex.output}</pre>
                </div>
              </div>
              {ex.explanation && (
                <p className="example-explanation">说明：{ex.explanation}</p>
              )}
            </div>
          ))}
        </section>

        <ResizeHandle
          direction="row"
          getSize={() => descW}
          onResize={(w) => {
            const max = (bodyRef.current?.clientWidth ?? w + EDITOR_MIN) - EDITOR_MIN;
            setDescW(Math.min(Math.max(DESC_MIN, w), Math.max(DESC_MIN, max)));
          }}
          onResizeEnd={() => saveNum(DESC_W_KEY, descW)}
        />

        <section className="editor-pane" ref={editorPaneRef}>
          <div className="editor-toolbar">
            <select value={lang} onChange={(e) => switchLang(e.target.value as Lang)}>
              {(Object.keys(LANG_LABEL) as Lang[]).map((l) => (
                <option key={l} value={l}>
                  {LANG_LABEL[l]}
                </option>
              ))}
            </select>
            <button className="btn-secondary" onClick={resetToTemplate}>
              重置代码
            </button>
            <span className="spacer" />
            <button className="btn-primary" onClick={handleRun} disabled={running}>
              {running ? "评测中…" : "运行"}
            </button>
          </div>

          <div className="editor-box">
            {/* 按语言重新挂载：撤销栈不跨语言，Cmd+Z 不会把上一门语言的代码撤回来 */}
            <CodeEditor key={lang} value={code} lang={lang} onChange={handleChange} />
          </div>

          {error && <pre className="compile-error">{error}</pre>}
          {/* 结果面板贴底：往上拖是放大 */}
          <ResizeHandle
            direction="col"
            reverse
            getSize={() => resultsH}
            onResize={(h) => {
              const max =
                (editorPaneRef.current?.clientHeight ?? h + EDITOR_BOX_MIN) - EDITOR_BOX_MIN;
              setResultsH(Math.min(Math.max(RESULTS_MIN, h), Math.max(RESULTS_MIN, max)));
            }}
            onResizeEnd={() => saveNum(RESULTS_H_KEY, resultsH)}
          />
          <div className="results-box" style={{ height: resultsH }}>
            <TestResults report={report} running={running} />
          </div>
        </section>
      </div>
    </div>
  );
}
