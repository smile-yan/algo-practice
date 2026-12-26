# Algo Practice

基于 Tauri 2 + React + TypeScript 的本地算法练习桌面应用。

## 特性

- 内置 6 道练习题（中文题面、样例与隐藏测试点）
- C / C++ / Python 3 三种语言，**编译与运行全部交给系统环境**：
  - C++：自动探测 `g++` / `clang++` / `c++`（`-O2 -std=c++17`）
  - C：自动探测 `gcc` / `clang` / `cc`（`-O2 -std=c11`）
  - Python：`python3` / `python`（先做语法预检）
- OJ 风格评测：逐测试点反馈 AC / WA / TLE / RE / CE，按 token 比较输出
- 代码草稿按「题目 + 语言」自动保存（localStorage），通过的题目带 ✓ 标记
- 浅色 / 深色主题，默认跟随系统外观，可在侧边栏手动切换

## 开发

前置：Node.js（nvm 已装 v24）、Rust、系统自带 clang 与 python3。

```bash
npm install
npm run tauri dev
```

## 构建

```bash
npm run tauri build
# 产物：src-tauri/target/release/bundle/macos/Algo Practice.app
```

## 添加新题目

在 `src-tauri/resources/problems/` 下新增一个 `<id>.json`，字段说明：

| 字段 | 含义 |
| --- | --- |
| `id` / `title` / `difficulty` / `tags` | 标识、标题、难度、标签 |
| `description` | Markdown 题面 |
| `input_format` / `output_format` | 输入 / 输出格式说明 |
| `constraints` | 数据范围（字符串数组） |
| `examples` | 样例（`input` / `output` / `explanation`） |
| `tests` | 评测数据：`input` + `expected` + `sample`（样例会展示在题面） |
| `time_limit_ms` / `memory_limit_mb` | 时限 / 内存限制 |
| `templates` | 各语言（`cpp` / `c` / `python`）初始代码 |

## 目录结构

```
src/                  React 前端（题面 Markdown 渲染、CodeMirror 6 编辑器、结果面板）
src-tauri/src/
  problems.rs         题目资源读取
  runner.rs           编译、运行、判题（系统工具链 + 超时控制 + token 比较）
src-tauri/resources/problems/   内置题目 JSON
```
