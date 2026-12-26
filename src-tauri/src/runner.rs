use serde::Serialize;
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::problems::Problem;

/// 输出/报错最多保留的长度。超过后继续读取并丢弃而不是关闭管道：
/// 管道一关，还在输出的程序就会因 EPIPE 崩溃，被误判为 RE
const MAX_CAPTURE: usize = 64 * 1024 * 1024;
/// 存入报告的文本截断长度
const MAX_REPORT_CHARS: usize = 2000;
/// 新编译程序首次执行的空跑上限。空跑只为消耗系统的首次启动检查
/// （macOS 上进程会被冻结最长约 3 秒），见 `warm_up`
const WARMUP_LIMIT: Duration = Duration::from_secs(4);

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

/// 捕获上限的可读形式，例如 `64 MB`
fn limit_label(cap: usize) -> String {
    if cap >= 1024 * 1024 {
        format!("{} MB", cap / (1024 * 1024))
    } else {
        format!("{} KB", cap / 1024)
    }
}

/// 读取到 EOF 为止，最多保留 `cap` 字节；返回 (内容, 是否超出上限)。
/// 超出部分继续读取并丢弃，不提前关闭管道
fn read_capped(mut reader: impl Read, cap: usize) -> (Vec<u8>, bool) {
    let mut buf = Vec::new();
    let _ = reader.by_ref().take(cap as u64).read_to_end(&mut buf);
    if buf.len() < cap {
        return (buf, false);
    }
    // 读满了上限，继续把剩余数据读掉
    let mut overflow = false;
    let mut chunk = [0u8; 64 * 1024];
    while let Ok(n) = reader.read(&mut chunk) {
        if n == 0 {
            break;
        }
        overflow = true;
    }
    (buf, overflow)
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
fn prepare(lang: Lang, workdir: &Path) -> Result<Box<dyn FnMut() -> Command>, String> {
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
                .args([
                    "-c",
                    "import ast,sys; ast.parse(open(sys.argv[1], encoding='utf-8').read())",
                    script.to_str().unwrap_or("main.py"),
                ])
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
    /// stdout 超过了捕获上限，`actual` 只是不完整的前缀
    overflow: bool,
}

/// 运行单组测试：喂 stdin、限时、收 stdout/stderr
fn run_case(
    spawn: &mut dyn FnMut() -> Command,
    input: &str,
    time_limit: Duration,
    capture_cap: usize,
) -> RunOutcome {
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
                overflow: false,
            };
        }
    };

    // stdin 写入放到独立线程：输入超过管道缓冲区（64 KB）而程序又不读 stdin 时，
    // 同步 write_all 会一直阻塞，后面的超时判定永远执行不到。
    // 程序退出或被杀后管道断开，线程自行结束；这里不等它，免得被持有管道的子进程拖住
    if let Some(mut stdin) = child.stdin.take() {
        let bytes = input.as_bytes().to_vec();
        std::thread::spawn(move || {
            // 程序提前退出导致管道断开是可接受的
            let _ = stdin.write_all(&bytes);
        });
    }

    // 单独线程收管道，避免程序输出超过管道缓冲（64KB）后死锁
    let stdout_pipe = child.stdout.take().expect("stdout piped");
    let stderr_pipe = child.stderr.take().expect("stderr piped");
    let stdout_thread = std::thread::spawn(move || read_capped(stdout_pipe, capture_cap));
    let stderr_thread = std::thread::spawn(move || read_capped(stderr_pipe, capture_cap));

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
                    overflow: false,
                };
            }
        }
    };

    let (stdout, overflow) = stdout_thread.join().unwrap_or_default();
    let (stderr, _) = stderr_thread.join().unwrap_or_default();
    let time_ms = start.elapsed().as_millis() as u64;

    if timed_out {
        return RunOutcome {
            status: CaseStatus::Tle,
            time_ms: time_limit.as_millis() as u64,
            actual: String::new(),
            overflow: false,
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
                overflow: false,
            };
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
            overflow,
        }
    } else {
        RunOutcome {
            status,
            time_ms,
            actual: text,
            overflow,
        }
    }
}

/// 新编译出的程序第一次运行前，系统会先做一次性的安全检查：macOS 上是 Gatekeeper 评估，
/// 带一次联网查询，查询期间进程被冻结 0.3 ~ 3 秒，期间启动同一程序的其他进程也一起排队等待。
/// 这段等待和程序快慢无关，却会被算进第一个测试点的耗时，足以把正确的程序判成 TLE。
/// 所以先拿第一组数据不计时空跑一次把检查消耗掉，输出全部丢弃；空跑自己停不下来就到上限杀掉。
/// 用真实数据而不是空输入：读到 EOF 就停不下来的程序不会每次评测都白等一个上限
fn warm_up(spawn: &mut dyn FnMut() -> Command, input: &str) {
    let start = Instant::now();
    let Some(stdin) = stdin_file(input) else {
        return;
    };
    if let Ok(mut child) = spawn()
        .stdin(Stdio::from(stdin))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        while let Ok(None) = child.try_wait() {
            if start.elapsed() >= WARMUP_LIMIT {
                let _ = child.kill();
                let _ = child.wait();
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// 把一组输入写进匿名临时文件并回到开头，当作 stdin 交给空跑的程序：
/// 不用管道和写入线程，程序不读也没关系；文件关闭时自动删除
fn stdin_file(input: &str) -> Option<std::fs::File> {
    let mut file = tempfile::tempfile().ok()?;
    file.write_all(input.as_bytes()).ok()?;
    file.rewind().ok()?;
    Some(file)
}

pub fn judge(problem: &Problem, lang_str: &str, source: &str) -> JudgeReport {
    judge_with_capture(problem, lang_str, source, MAX_CAPTURE)
}

/// `capture_cap` 为 stdout/stderr 的保留上限；完整读取后再比较，截断只发生在报告展示上
fn judge_with_capture(
    problem: &Problem,
    lang_str: &str,
    source: &str,
    capture_cap: usize,
) -> JudgeReport {
    let lang = match Lang::parse(lang_str) {
        Ok(l) => l,
        Err(e) => {
            return JudgeReport {
                overall: CaseStatus::Ce,
                compile_error: Some(e),
                cases: Vec::new(),
            };
        }
    };

    let workdir = match tempfile::tempdir() {
        Ok(d) => d,
        Err(e) => {
            return JudgeReport {
                overall: CaseStatus::Ce,
                compile_error: Some(format!("创建临时目录失败: {e}")),
                cases: Vec::new(),
            };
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
            };
        }
    };

    // 新编译出的二进制先用第一组数据不计时空跑一次，吸收系统的首次启动检查，见 warm_up。
    // Python 执行的是系统里早已存在的解释器，没有这一步
    if matches!(lang, Lang::Cpp | Lang::C) {
        if let Some(first) = problem.tests.first() {
            warm_up(&mut *spawn, &first.input);
        }
    }

    let time_limit = Duration::from_millis(problem.time_limit_ms.max(100));
    let mut cases = Vec::new();

    for (i, test) in problem.tests.iter().enumerate() {
        let outcome = run_case(&mut *spawn, &test.input, time_limit, capture_cap);
        // 输出超过上限时没法完整比较。管道是读到 EOF 才结束的，程序正常退出，所以判 WA 而不是 RE
        let output_overflow = outcome.overflow && outcome.status == CaseStatus::Ac;
        let status = match outcome.status {
            CaseStatus::Ac if output_overflow => CaseStatus::Wa,
            CaseStatus::Ac => {
                if tokens_equal(&outcome.actual, &test.expected) {
                    CaseStatus::Ac
                } else {
                    CaseStatus::Wa
                }
            }
            other => other,
        };
        let actual = if output_overflow {
            format!(
                "{}\n…(输出超过 {} 上限，已截断)",
                truncate(&outcome.actual),
                limit_label(capture_cap)
            )
        } else {
            truncate(&outcome.actual)
        };
        cases.push(CaseResult {
            index: i + 1,
            status,
            time_ms: outcome.time_ms,
            actual,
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
pub async fn run_problem(
    app: tauri::AppHandle,
    id: String,
    lang: String,
    source: String,
) -> Result<JudgeReport, String> {
    // 判题要编译并串行跑完所有测试点。同步 command 会在主线程内联执行，
    // 评测期间窗口拖不动也点不了，所以挪到阻塞线程池
    tauri::async_runtime::spawn_blocking(move || -> Result<JudgeReport, String> {
        let problem = crate::problems::get_problem(app, id)?;
        Ok(judge(&problem, &lang, &source))
    })
    .await
    .map_err(|e| format!("评测任务异常退出: {e}"))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::problems::{Example, Templates, TestCase};
    use std::io::Cursor;
    use std::time::{SystemTime, UNIX_EPOCH};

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
        let problem = make_problem(vec![("1 2", "3"), ("10 20", "30"), ("5 6", "11")], 2000);
        let report = judge(
            &problem,
            "python",
            "a, b = map(int, input().split()); print(a + b)",
        );
        assert_eq!(report.overall, CaseStatus::Ac);
        assert!(report.cases.iter().all(|c| c.status == CaseStatus::Ac));

        let bad = judge(
            &problem,
            "python",
            "a, b = map(int, input().split()); print(a - b)",
        );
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
    fn judge_cpp_fresh_binary_not_tle_on_first_cases() {
        if find_tool(&["g++", "clang++", "c++"]).is_none() {
            eprintln!("跳过：无 C++ 编译器");
            return;
        }
        // 新编译的程序首次执行前，系统会先做一次性的安全检查（macOS 上 Gatekeeper 会联网查询，
        // 查询期间进程被冻结 0.3 ~ 3 秒）。时限压到低于这段冻结，前几个测试点也必须 AC：
        // 说明等待被空跑吸收，没有算进运行时间。
        // 检查结果按二进制内容缓存，固定源码第二次运行就不会再被冻结，所以每次塞一个不同的数
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let source = format!(
            "#include <iostream>\nint main(){{long long a,b;std::cin>>a>>b;if(a=={}&&b=={})return 2;std::cout<<a+b<<'\\n';}}",
            (nonce >> 32) as u32,
            nonce as u32,
        );
        let problem = make_problem(vec![("3 4", "7"), ("100 200", "300"), ("0 0", "0")], 200);
        let report = judge(&problem, "cpp", &source);
        assert_eq!(report.overall, CaseStatus::Ac, "{report:?}");
        assert!(report.cases.iter().all(|c| c.status == CaseStatus::Ac));
    }

    #[test]
    fn warm_up_kills_program_that_never_exits() {
        // 空跑停不下来时必须被上限杀掉，否则整个评测卡在这一步。
        // 程序 30 秒后自行退出，这样回归时（杀不掉）测试以耗时断言失败，而不是挂死
        let python = find_tool(&["python3", "python"]).expect("未找到 Python 解释器");
        let start = Instant::now();
        warm_up(
            &mut || {
                let mut cmd = Command::new(&python);
                cmd.args(["-c", "import time; time.sleep(30)"]);
                cmd
            },
            "",
        );
        let elapsed = start.elapsed();
        assert!(
            elapsed >= WARMUP_LIMIT && elapsed < WARMUP_LIMIT + Duration::from_secs(5),
            "空跑没有在上限处结束: {elapsed:?}"
        );
    }

    #[test]
    fn stdin_file_holds_input_and_reads_from_start() {
        // 空跑喂的是第一组数据：内容要完整，读指针要回到开头
        let mut file = stdin_file("3 4\n").expect("创建临时文件失败");
        let mut text = String::new();
        file.read_to_string(&mut text).unwrap();
        assert_eq!(text, "3 4\n");

        let mut empty = stdin_file("").expect("创建临时文件失败");
        let mut text = String::new();
        empty.read_to_string(&mut text).unwrap();
        assert_eq!(text, "");
    }

    #[test]
    fn judge_tle_on_infinite_loop() {
        let problem = make_problem(vec![("1", "1")], 300);
        let report = judge(&problem, "python", "while True: pass");
        assert_eq!(report.overall, CaseStatus::Tle);
    }

    #[test]
    fn truncate_long_output() {
        let s = "x".repeat(5000);
        let t = truncate(&s);
        assert!(t.ends_with("…(已截断)"));
        assert!(t.chars().count() < 2100);
    }

    #[test]
    fn big_input_unread_stdin_still_hits_tle() {
        // 输入 200 KB 超过管道缓冲区，程序不读 stdin：
        // 写入不能挡住超时判定。程序 5 秒后自行退出，这样回归时测试会以 WA 失败而不是挂死
        let input = "x".repeat(200 * 1024);
        let problem = make_problem(vec![(input.as_str(), "1")], 300);
        let start = Instant::now();
        let report = judge(&problem, "python", "import time; time.sleep(5)");
        assert_eq!(report.overall, CaseStatus::Tle);
        assert!(
            start.elapsed() < Duration::from_secs(4),
            "超时判定被 stdin 写入拖住: {:?}",
            start.elapsed()
        );
    }

    #[test]
    fn large_output_correct_program_is_ac() {
        // 输出 588889 字符，远超旧的 64 KB 读取上限：
        // 读完之前关闭管道会让程序因 EPIPE 崩溃，被误判为 RE
        let expected: String = (0..100_000)
            .map(|i| i.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(expected.len(), 588_889);
        let problem = make_problem(vec![("1", expected.as_str())], 5000);
        let report = judge(
            &problem,
            "python",
            "import sys; sys.stdout.write(' '.join(map(str, range(100000))))",
        );
        assert_eq!(report.overall, CaseStatus::Ac);
        assert!(report.cases.iter().all(|c| c.status == CaseStatus::Ac));
    }

    #[test]
    fn read_capped_keeps_cap_and_reports_overflow() {
        let data = vec![b'x'; 200 * 1024];
        let (buf, overflow) = read_capped(Cursor::new(&data[..]), 64 * 1024);
        assert_eq!(buf.len(), 64 * 1024);
        assert!(overflow);

        let (buf, overflow) = read_capped(Cursor::new(&data[..1000]), 64 * 1024);
        assert_eq!(buf.len(), 1000);
        assert!(!overflow);

        // 恰好等于上限：后面没有多余数据，不算超出
        let (buf, overflow) = read_capped(Cursor::new(&data[..64 * 1024]), 64 * 1024);
        assert_eq!(buf.len(), 64 * 1024);
        assert!(!overflow);
    }

    #[test]
    fn output_over_limit_is_wa_not_re() {
        // 超过上限的输出被继续读掉而不是关管道：程序正常退出，判 WA 并说明原因，而不是 RE
        let cap = 64 * 1024;
        let problem = make_problem(vec![("1", "x")], 5000);
        let report = judge_with_capture(
            &problem,
            "python",
            "import os; os.write(1, b'x' * 200000)",
            cap,
        );
        assert_eq!(report.overall, CaseStatus::Wa);
        let case = &report.cases[0];
        assert_eq!(case.status, CaseStatus::Wa);
        assert!(case.actual.contains("输出超过 64 KB 上限"));
        // 报告里只保留截断后的前缀
        assert!(case.actual.chars().count() < 2100);
    }

    #[test]
    fn judge_runs_on_async_runtime() {
        // run_problem 把 judge 交给 spawn_blocking，这里确认这条路径能正常拿到报告
        let problem = make_problem(vec![("1 2", "3")], 2000);
        let report = tauri::async_runtime::block_on(tauri::async_runtime::spawn_blocking(
            move || -> Result<JudgeReport, String> {
                Ok(judge(
                    &problem,
                    "python",
                    "a, b = map(int, input().split()); print(a + b)",
                ))
            },
        ))
        .expect("评测任务异常退出")
        .expect("评测失败");
        assert_eq!(report.overall, CaseStatus::Ac);
    }
}
