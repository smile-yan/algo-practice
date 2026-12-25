import type { CaseStatus, JudgeReport } from "../lib/api";

const STATUS_LABEL: Record<CaseStatus, string> = {
  AC: "通过",
  WA: "答案错误",
  TLE: "超时",
  RE: "运行错误",
  CE: "编译失败",
};

interface Props {
  report: JudgeReport | null;
  running: boolean;
}

export default function TestResults({ report, running }: Props) {
  if (running) {
    return <div className="results-empty">评测中…（编译使用系统 g++/clang、python3）</div>;
  }
  if (!report) {
    return <div className="results-empty">点击「运行」后在此查看每个测试点的结果</div>;
  }

  const passCount = report.cases.filter((c) => c.status === "AC").length;

  return (
    <div className="results">
      <div className="results-summary">
        <span className={`status-badge st-${report.overall}`}>
          {STATUS_LABEL[report.overall]}
        </span>
        <span className="results-count">
          {passCount} / {report.cases.length} 个测试点通过
        </span>
      </div>

      {report.compile_error && (
        <pre className="compile-error">{report.compile_error}</pre>
      )}

      <table className="results-table">
        <thead>
          <tr>
            <th>#</th>
            <th>状态</th>
            <th>耗时</th>
            <th>详情</th>
          </tr>
        </thead>
        <tbody>
          {report.cases.map((c) => (
            <CaseRow key={c.index} case={c} />
          ))}
        </tbody>
      </table>
    </div>
  );
}

function CaseRow({ case: c }: { case: JudgeReport["cases"][number] }) {
  const expandable = c.status !== "AC" && (c.actual || c.expected);
  return (
    <>
      <tr>
        <td>{c.index}</td>
        <td>
          <span className={`status-badge st-${c.status}`}>{c.status}</span>
        </td>
        <td>{c.time_ms} ms</td>
        <td>
          {expandable ? (
            <details>
              <summary>查看输出对比</summary>
              <div className="io-compare">
                <div>
                  <div className="io-label">你的输出（{c.status === "RE" ? "stderr" : "stdout"}）</div>
                  <pre>{c.actual || "(空)"}</pre>
                </div>
                <div>
                  <div className="io-label">期望输出</div>
                  <pre>{c.expected || "(空)"}</pre>
                </div>
              </div>
            </details>
          ) : (
            <span className="results-ok">—</span>
          )}
        </td>
      </tr>
    </>
  );
}
