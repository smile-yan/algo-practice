import { useCallback, useEffect, useState } from "react";
import { getProblem, listProblems, type Problem, type ProblemSummary } from "./lib/api";
import { loadPassed, markPassed } from "./lib/storage";
import ProblemList from "./components/ProblemList";
import ProblemView from "./components/ProblemView";

export default function App() {
  const [problems, setProblems] = useState<ProblemSummary[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [problem, setProblem] = useState<Problem | null>(null);
  const [passed, setPassed] = useState<Set<string>>(() => loadPassed());
  const [loadError, setLoadError] = useState<string | null>(null);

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

  return (
    <div className="app">
      <aside className="sidebar">
        <div className="sidebar-title">Algo Practice</div>
        {loadError && <div className="sidebar-error">{loadError}</div>}
        <ProblemList
          problems={problems}
          activeId={activeId}
          passed={passed}
          onSelect={setActiveId}
        />
      </aside>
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
