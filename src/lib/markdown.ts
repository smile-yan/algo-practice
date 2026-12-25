import { marked } from "marked";

// 题目 JSON 是应用自带的可信本地数据，直接 innerHTML 渲染
export function renderMarkdown(md: string): string {
  return marked.parse(md, { async: false, gfm: true });
}
