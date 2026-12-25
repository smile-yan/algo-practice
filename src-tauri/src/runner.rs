use serde::Serialize;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::problems::Problem;

/// 输出/报错回显的最大长度，超出截断，避免报告过大
const MAX_CAPTURE: usize = 64 * 1024;
/// 存入报告的文本截断长度
const MAX_REPORT_CHARS: usize = 2000;

#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "UPPERCASE")]
pub enum CaseStatus {
    Ac,
    Wa,
    Tle,
    Re,
    Ce,
}

#[derive(Serialize, Clone, Debug)]
pub struct CaseResult {
    pub index: usize,
    pub status: CaseStatus,
    pub time_ms: u64,
    pub actual: String,
    pub expected: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct JudgeReport {
    pub overall: CaseStatus,
    pub compile_error: Option<String>,
    pub cases: Vec<CaseResult>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lang {
    Cpp,
    C,
    Python,
}

impl Lang {
    fn parse(s: &str) -> Result<Self, String> {
        match s {
            "cpp" => Ok(Lang::Cpp),
            "c" => Ok(Lang::C),
            "python" => Ok(Lang::Python),
            other => Err(format!("不支持的语言: {other}")),
        }
    }

    fn source_file(&self) -> &'static str {
        match self {
            Lang::Cpp => "main.cpp",
            Lang::C => "main.c",
            Lang::Python => "main.py",
        }
    }
}

/// OJ 标准判法：按空白切分后逐 token 比较，忽略行尾空格与空行差异
fn tokens_equal(a: &str, b: &str) -> bool {
    a.split_whitespace().eq(b.split_whitespace())
}

fn truncate(s: &str) -> String {
    let mut chars = s.chars();
    let head: String = chars.by_ref().take(MAX_REPORT_CHARS).collect();
    if chars.next().is_some() {
        format!("{head}…(已截断)")
    } else {
        head
    }
}

/// 在 PATH 中依次探测可用工具
fn find_tool(candidates: &[&str]) -> Option<String> {
    candidates
        .iter()
        .find(|name| {
            Command::new(name)
                .arg("--version")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        })
        .map(|s| s.to_string())
}

/// 编译（或 Python 语法预检），成功返回待运行程序的启动方式
fn prepare(
    lang: Lang,
    workdir: &Path,
) -> Result<Box<dyn FnMut() -> Command>, String> {
    match lang {
        Lang::Cpp => {
            let compiler = find_tool(&["g++", "clang++", "c++"])
                .ok_or_else(|| "未找到 C++ 编译器（尝试 g++/clang++/c++ 均失败）".to_string())?;
            let source = workdir.join("main.cpp");
            let output = workdir.join("main");
            let out = Command::new(&compiler)
                .args(["-O2", "-std=c++17", "-o"])
                .arg(&output)
                .arg(&source)
                .output()
                .map_err(|e| format!("启动编译器 {compiler} 失败: {e}"))?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).to_string());
            }
            Ok(Box::new(move || Command::new(&output)))
        }
        Lang::C => {
            let compiler = find_tool(&["gcc", "clang", "cc"])
                .ok_or_else(|| "未找到 C 编译器（尝试 gcc/clang/cc 均失败）".to_string())?;
            let source = workdir.join("main.c");
            let output = workdir.join("main");
            let out = Command::new(&compiler)
                .args(["-O2", "-std=c11", "-o"])
                .arg(&output)
                .arg(&source)
                .output()
                .map_err(|e| format!("启动编译器 {compiler} 失败: {e}"))?;
            if !out.status.success() {
                return Err(String::from_utf8_lossy(&out.stderr).to_string());
            }
            Ok(Box::new(move || Command::new(&output)))
        }
        Lang::Python => {
            let interpreter = find_tool(&["python3", "python"])
                .ok_or_else(|| "未找到 Python 解释器（尝试 python3/python 均失败）".to_string())?;
            let script = workdir.join("main.py");
            // 语法预检，把语法错误归类为 CE 而不是运行期 RE
            let check = Command::new(&interpreter)
                .args(["-c", "import ast,sys; ast.parse(open(sys.argv[1], encoding='utf-8').read())", script.to_str().unwrap_or("main.py")])
                .output()
                .map_err(|e| format!("启动 Python 解释器 {interpreter} 失败: {e}"))?;
            if !check.status.success() {
                return Err(String::from_utf8_lossy(&check.stderr).to_string());
            }
            Ok(Box::new(move || {
                let mut cmd = Command::new(&interpreter);
                cmd.arg(&script);
                cmd
            }))
        }
    }
}

struct RunOutcome {
    status: CaseStatus,
    time_ms: u64,
    actual: String,
}

/// 运行单组测试：喂 stdin、限时、收 stdout/stderr
fn run_case(spawn: &mut dyn FnMut() -> Command, input: &str, time_limit: Duration) -> RunOutcome {
    let start = Instant::now();
    let mut child = match spawn()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            return RunOutcome {
                status: CaseStatus::Re,
                time_ms: 0,
                actual: format!("无法启动程序: {e}"),
            }
        }
    };

    if let Some(mut stdin) = child.stdin.take() {
        // 程序提前退出导致管道断开是可接受的
        let _ = stdin.write_all(input.as_bytes());
    }

    // 单独线程收管道，避免程序输出超过管道缓冲（64KB）后死锁
    let mut stdout_pipe = child.stdout.take().expect("stdout piped");
    let mut stderr_pipe = child.stderr.take().expect("stderr piped");
    let stdout_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout_pipe
            .by_ref()
            .take(MAX_CAPTURE as u64)
            .read_to_end(&mut buf);
        buf
    });
    let stderr_thread = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stderr_pipe
            .by_ref()
            .take(MAX_CAPTURE as u64)
            .read_to_end(&mut buf);
        buf
    });

    let timed_out = loop {
        match child.try_wait() {
            Ok(Some(_)) => break false,
            Ok(None) => {
                if start.elapsed() >= time_limit {
                    let _ = child.kill();
                    let _ = child.wait();
                    break true;
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return RunOutcome {
                    status: CaseStatus::Re,
                    time_ms: start.elapsed().as_millis() as u64,
                    actual: format!("等待程序结束失败: {e}"),
                };
            }
        }
    };

    let stdout = stdout_thread.join().unwrap_or_default();
    let stderr = stderr_thread.join().unwrap_or_default();
    let time_ms = start.elapsed().as_millis() as u64;

    if timed_out {
        return RunOutcome {
            status: CaseStatus::Tle,
            time_ms: time_limit.as_millis() as u64,
            actual: String::new(),
        };
    }

    let status = match child.wait() {
        Ok(s) if s.success() => CaseStatus::Ac,
        Ok(_) => CaseStatus::Re,
        Err(e) => {
            return RunOutcome {
                status: CaseStatus::Re,
                time_ms,
                actual: format!("获取退出状态失败: {e}"),
            }
        }
    };

    let text = String::from_utf8_lossy(&stdout).to_string();
    let err_text = String::from_utf8_lossy(&stderr).to_string();
    if status == CaseStatus::Re && !err_text.trim().is_empty() {
        // 运行错误时把 stderr 回显给用户，方便定位
        RunOutcome {
            status,
            time_ms,
            actual: err_text,
        }
    } else {
        RunOutcome {
            status,
            time_ms,
            actual: text,
        }
    }
}

pub fn judge(problem: &Problem, lang_str: &str, source: &str) -> JudgeReport {
    let lang = match Lang::parse(lang_str) {
        Ok(l) => l,
        Err(e) => {
            return JudgeReport {
                overall: CaseStatus::Ce,
                compile_error: Some(e),
                cases: Vec::new(),
            }
        }
    };

    let workdir = match tempfile::tempdir() {
        Ok(d) => d,
        Err(e) => {
            return JudgeReport {
                overall: CaseStatus::Ce,
                compile_error: Some(format!("创建临时目录失败: {e}")),
                cases: Vec::new(),
            }
        }
    };
    let src_path: PathBuf = workdir.path().join(lang.source_file());
    if let Err(e) = std::fs::write(&src_path, source) {
        return JudgeReport {
            overall: CaseStatus::Ce,
            compile_error: Some(format!("写入源代码失败: {e}")),
            cases: Vec::new(),
        };
    }

    let mut spawn = match prepare(lang, workdir.path()) {
        Ok(s) => s,
        Err(ce) => {
            return JudgeReport {
                overall: CaseStatus::Ce,
                compile_error: Some(ce),
                cases: Vec::new(),
            }
        }
    };

    let time_limit = Duration::from_millis(problem.time_limit_ms.max(100));
    let mut cases = Vec::new();

    for (i, test) in problem.tests.iter().enumerate() {
        let outcome = run_case(&mut *spawn, &test.input, time_limit);
        let status = match outcome.status {
            CaseStatus::Ac => {
                if tokens_equal(&outcome.actual, &test.expected) {
                    CaseStatus::Ac
                } else {
                    CaseStatus::Wa
                }
            }
            other => other,
        };
        cases.push(CaseResult {
            index: i + 1,
            status,
            time_ms: outcome.time_ms,
            actual: truncate(&outcome.actual),
            expected: truncate(&test.expected),
        });
    }

    let overall = cases
        .iter()
        .map(|c| c.status)
        .find(|&s| s != CaseStatus::Ac)
        .unwrap_or(CaseStatus::Ac);

    JudgeReport {
        overall,
        compile_error: None,
        cases,
    }
}

#[tauri::command]
pub fn run_problem(
    app: tauri::AppHandle,
    id: String,
    lang: String,
    source: String,
) -> Result<JudgeReport, String> {
    let problem = crate::problems::get_problem(app, id)?;
    Ok(judge(&problem, &lang, &source))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::problems::{Example, Templates, TestCase};

    fn make_problem(tests: Vec<(&str, &str)>, time_limit_ms: u64) -> Problem {
        Problem {
            id: "test".into(),
            title: "test".into(),
            difficulty: "入门".into(),
            tags: vec![],
            description: String::new(),
            input_format: String::new(),
            output_format: String::new(),
            constraints: vec![],
            examples: Vec::<Example>::new(),
            tests: tests
                .into_iter()
                .map(|(i, e)| TestCase {
                    input: i.into(),
                    expected: e.into(),
                    sample: false,
                })
                .collect(),
            time_limit_ms,
            memory_limit_mb: 256,
            templates: Templates {
                cpp: String::new(),
                c: String::new(),
                python: String::new(),
            },
        }
    }

    #[test]
    fn token_compare_ignores_whitespace() {
        assert!(tokens_equal("1 2 3\n", "  1   2   3  "));
        assert!(tokens_equal("a b\nc\n", "a\nb c"));
        assert!(!tokens_equal("1 2 3", "1 2 4"));
        assert!(!tokens_equal("1 2", "1 2 3"));
        assert!(tokens_equal("", "  \n "));
    }

    #[test]
    fn judge_python_ac_and_wa() {
        let problem = make_problem(
            vec![("1 2", "3"), ("10 20", "30"), ("5 6", "11")],
            2000,
        );
        let report = judge(
            &problem,
            "python",
            "a, b = map(int, input().split()); print(a + b)",
        );
        assert_eq!(report.overall, CaseStatus::Ac);
        assert!(report.cases.iter().all(|c| c.status == CaseStatus::Ac));

        let bad = judge(&problem, "python", "a, b = map(int, input().split()); print(a - b)");
        assert_eq!(bad.overall, CaseStatus::Wa);
        assert_eq!(bad.cases[0].status, CaseStatus::Wa);
    }

    #[test]
    fn judge_python_re_reports_stderr() {
        let problem = make_problem(vec![("1", "1")], 2000);
        let report = judge(&problem, "python", "raise ValueError('boom')");
        assert_eq!(report.overall, CaseStatus::Re);
        assert!(report.cases[0].actual.contains("boom"));
    }

    #[test]
    fn judge_python_syntax_error_is_ce() {
        let problem = make_problem(vec![("1", "1")], 2000);
        let report = judge(&problem, "python", "def broken(:\n  pass");
        assert_eq!(report.overall, CaseStatus::Ce);
        assert!(report.compile_error.unwrap().contains("SyntaxError"));
    }

    #[test]
    fn judge_cpp_pipeline() {
        if find_tool(&["g++", "clang++", "c++"]).is_none() {
            eprintln!("跳过：无 C++ 编译器");
            return;
        }
        let problem = make_problem(vec![("3 4", "7"), ("100 200", "300")], 5000);
        let report = judge(
            &problem,
            "cpp",
            "#include <iostream>\nint main(){long long a,b;std::cin>>a>>b;std::cout<<a+b<<'\\n';}",
        );
        assert_eq!(report.overall, CaseStatus::Ac);

        let bad = judge(
            &problem,
            "cpp",
            "#include <iostream>\nint main(){long long a,b;std::cin>>a>>b;std::cout<<a*b;}",
        );
        assert_eq!(bad.overall, CaseStatus::Wa);
    }

    #[test]
    fn judge_cpp_compile_error_is_ce() {
        if find_tool(&["g++", "clang++", "c++"]).is_none() {
            eprintln!("跳过：无 C++ 编译器");
            return;
        }
        let problem = make_problem(vec![("1", "1")], 5000);
        let report = judge(&problem, "cpp", "int main( { this is not c++");
        assert_eq!(report.overall, CaseStatus::Ce);
        assert!(!report.compile_error.unwrap().is_empty());
    }

    #[test]
    fn judge_tle_on_infinite_loop() {
        let problem = make_problem(vec![("1", "1")], 300);
        let report = judge(
            &problem,
            "python",
            "while True: pass",
        );
        assert_eq!(report.overall, CaseStatus::Tle);
    }

    #[test]
    fn truncate_long_output() {
        let s = "x".repeat(5000);
        let t = truncate(&s);
        assert!(t.ends_with("…(已截断)"));
        assert!(t.chars().count() < 2100);
    }
}
