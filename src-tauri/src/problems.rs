use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Example {
    pub input: String,
    pub output: String,
    pub explanation: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct TestCase {
    pub input: String,
    pub expected: String,
    #[serde(default)]
    pub sample: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Templates {
    pub cpp: String,
    pub c: String,
    pub python: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Problem {
    pub id: String,
    pub title: String,
    pub difficulty: String,
    pub tags: Vec<String>,
    pub description: String,
    pub input_format: String,
    pub output_format: String,
    pub constraints: Vec<String>,
    pub examples: Vec<Example>,
    pub tests: Vec<TestCase>,
    pub time_limit_ms: u64,
    pub memory_limit_mb: u64,
    pub templates: Templates,
}

#[derive(Serialize, Clone, Debug)]
pub struct ProblemSummary {
    pub id: String,
    pub title: String,
    pub difficulty: String,
    pub tags: Vec<String>,
}

pub fn problems_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .resolve("resources/problems", tauri::path::BaseDirectory::Resource)
        .map_err(|e| format!("无法定位题目资源目录: {e}"))
}

fn read_problem(path: PathBuf) -> Result<Problem, String> {
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("读取题目失败 {}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("解析题目失败 {}: {e}", path.display()))
}

#[tauri::command]
pub fn list_problems(app: AppHandle) -> Result<Vec<ProblemSummary>, String> {
    let dir = problems_dir(&app)?;
    let mut out = Vec::new();
    let entries = std::fs::read_dir(&dir).map_err(|e| format!("读取题目目录失败: {e}"))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        if let Ok(p) = read_problem(path) {
            out.push(ProblemSummary {
                id: p.id,
                title: p.title,
                difficulty: p.difficulty,
                tags: p.tags,
            });
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(out)
}

#[tauri::command]
pub fn get_problem(app: AppHandle, id: String) -> Result<Problem, String> {
    let dir = problems_dir(&app)?;
    let path = dir.join(format!("{id}.json"));
    if !path.is_file() {
        return Err(format!("题目不存在: {id}"));
    }
    read_problem(path)
}
