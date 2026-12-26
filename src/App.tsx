import { useCallback, useEffect, useState } from "react";
import { getProblem, listProblems, type Problem, type ProblemSummary } from "./lib/api";
import { loadBool, loadNum, loadPassed, markPassed, saveBool, saveNum } from "./lib/storage";
import ProblemList from "./components/ProblemList";
import ProblemView from "./components/ProblemView";
import ResizeHandle from "./components/ResizeHandle";
import ThemeSwitch from "./components/ThemeSwitch";

const SIDEBAR_W_KEY = "algo:ui.sidebarW";
const SIDEBAR_COLLAPSED_KEY = "algo:ui.sidebarCollapsed";
const SIDEBAR_MIN = 180;
const SIDEBAR_MAX = 480;
const MAIN_MIN = 420;

export default function App() {
  const [problems, setProblems] = useState<ProblemSummary[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [problem, setProblem] = useState<Problem | null>(null);
  const [passed, setPassed] = useState<Set<string>>(() => loadPassed());
  const [loadError, setLoadError] = useState<string | null>(null);

  const [sidebarW, setSidebarW] = useState(() => loadNum(SIDEBAR_W_KEY, 260));
  const [collapsed, setCollapsed] = useState(() => loadBool(SIDEBAR_COLLAPSED_KEY, false));

  useEffect(() => {
    listProblems()
      .then((list) => {
        setProblems(list);
        if (list.length > 0) {
          setActiveId(list[0].id);
        }
      })
      .catch((e) => setLoadError(String(e)));
  }, []);

  useEffect(() => {
    if (!activeId) {
      setProblem(null);
      return;
    }
    getProblem(activeId)
      .then(setProblem)
      .catch((e) => setLoadError(String(e)));
  }, [activeId]);

  const handlePassed = useCallback((id: string) => {
    setPassed(markPassed(id));
  }, []);

  function toggleCollapsed(next: boolean) {
    setCollapsed(next);
    saveBool(SIDEBAR_COLLAPSED_KEY, next);
  }

  // 窗口缩小或缩放时重新钳制侧边栏宽度，避免主区域被挤没
  useEffect(() => {
    const clamp = () => {
      const maxW = Math.min(
        SIDEBAR_MAX,
        Math.max(SIDEBAR_MIN, window.innerWidth - MAIN_MIN),
      );
      setSidebarW((w) => Math.min(w, maxW));
    };
    clamp();
    window.addEventListener("resize", clamp);
    return () => window.removeEventListener("resize", clamp);
  }, []);

  return (
    <div className="app">
      {collapsed ? (
        <div className="sidebar-rail">
          <button
            className="rail-btn"
            onClick={() => toggleCollapsed(false)}
            title="展开题目列表"
          >
            »
          </button>
          <ThemeSwitch />
          <span className="rail-title">Algo Practice</span>
        </div>
      ) : (
        <>
          <aside className="sidebar" style={{ width: sidebarW }}>
            <div className="sidebar-title">
              <span className="sidebar-name">Algo Practice</span>
              <div className="sidebar-actions">
                <ThemeSwitch />
                <button
                  className="icon-btn"
                  onClick={() => toggleCollapsed(true)}
                  title="折叠侧边栏"
                >
                  «
                </button>
              </div>
            </div>
            {loadError && <div className="sidebar-error">{loadError}</div>}
            <ProblemList
              problems={problems}
              activeId={activeId}
              passed={passed}
              onSelect={setActiveId}
            />
          </aside>
          <ResizeHandle
            direction="row"
            getSize={() => sidebarW}
            onResize={(w) => setSidebarW(Math.min(SIDEBAR_MAX, Math.max(SIDEBAR_MIN, w)))}
            onResizeEnd={() => saveNum(SIDEBAR_W_KEY, sidebarW)}
          />
        </>
      )}
      <main className="main">
        {problem ? (
          <ProblemView key={problem.id} problem={problem} onPassed={handlePassed} />
        ) : (
          <div className="results-empty">加载中…</div>
        )}
      </main>
    </div>
  );
}
