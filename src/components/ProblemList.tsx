import type { ProblemSummary } from "../lib/api";

interface Props {
  problems: ProblemSummary[];
  activeId: string | null;
  passed: Set<string>;
  onSelect: (id: string) => void;
}

const DIFFICULTY_CLASS: Record<string, string> = {
  入门: "diff-entry",
  简单: "diff-easy",
  中等: "diff-medium",
  困难: "diff-hard",
};

export default function ProblemList({ problems, activeId, passed, onSelect }: Props) {
  return (
    <ul className="problem-list">
      {problems.map((p) => (
        <li key={p.id}>
          <button
            className={`problem-item ${p.id === activeId ? "active" : ""}`}
            onClick={() => onSelect(p.id)}
          >
            <span className="problem-item-title">
              {passed.has(p.id) && <span className="pass-icon" title="已通过">✓</span>}
              {p.title}
            </span>
            <span className={`diff-badge ${DIFFICULTY_CLASS[p.difficulty] ?? ""}`}>
              {p.difficulty}
            </span>
          </button>
        </li>
      ))}
      {problems.length === 0 && <li className="empty-hint">暂无题目</li>}
    </ul>
  );
}
