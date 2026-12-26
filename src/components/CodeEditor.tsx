import CodeMirror from "@uiw/react-codemirror";
import { cpp } from "@codemirror/lang-cpp";
import { python } from "@codemirror/lang-python";
import { oneDark } from "@codemirror/theme-one-dark";
import { indentLess, indentMore, insertNewlineAndIndent } from "@codemirror/commands";
import { syntaxTree } from "@codemirror/language";
import {
  Prec,
  countColumn,
  type EditorState,
  type StateCommand,
} from "@codemirror/state";
import { keymap } from "@codemirror/view";
import { lightEditorTheme } from "../lib/editor-theme";
import type { Lang } from "../lib/api";
import { useTheme } from "./ThemeProvider";

type SyntaxNode = ReturnType<ReturnType<typeof syntaxTree>["resolveInner"]>;

interface Props {
  value: string;
  lang: Lang;
  onChange: (value: string) => void;
}

/** 一个 Tab 的列数，同时是缩进宽度（对应 basicSetup.tabSize） */
const TAB_SIZE = 4;

const spaces = (n: number) => " ".repeat(Math.max(0, n));
const nextStop = (col: number) => col + (TAB_SIZE - (col % TAB_SIZE));

/**
 * Tab：在光标处补空格到下一个制表位。
 * CodeMirror 默认把 Tab 绑定为“整行缩进一级”，光标在行尾或行中时整行都会右移；
 * 只有跨行选区，或选区落在行首缩进里时，才按整行缩进处理。
 */
const tabToNextStop: StateCommand = ({ state, dispatch }) => {
  if (state.readOnly) return false;
  const range = state.selection.main;
  const line = state.doc.lineAt(range.from);
  const indent = /^[ \t]*/.exec(line.text)?.[0].length ?? 0;
  if (
    state.selection.ranges.length > 1 ||
    range.to > line.to ||
    (!range.empty && range.to <= line.from + indent)
  ) {
    return indentMore({ state, dispatch });
  }

  let change: { from: number; to?: number; insert: string };
  if (!range.empty) {
    // 行内选区：用缩进替换选中内容
    const col = countColumn(line.text, TAB_SIZE, range.from - line.from);
    change = { from: range.from, to: range.to, insert: spaces(nextStop(col) - col) };
  } else if (range.from < line.from + indent) {
    // 光标在行首缩进里：跳到下一个制表位，现有缩进不够时才补齐
    const col = countColumn(line.text, TAB_SIZE, range.from - line.from);
    const width = countColumn(line.text, TAB_SIZE, indent);
    const target = Math.max(width, nextStop(col));
    change = { from: line.from, to: line.from + indent, insert: spaces(target) };
  } else {
    const col = countColumn(line.text, TAB_SIZE, range.from - line.from);
    change = { from: range.from, insert: spaces(nextStop(col) - col) };
  }
  dispatch(
    state.update({
      changes: change,
      selection: { anchor: change.from + change.insert.length },
      scrollIntoView: true,
      userEvent: "input",
    }),
  );
  return true;
};

interface CommentTokens {
  line?: string;
  block?: { open: string; close: string };
}

/**
 * 光标是否在指定名称的注释节点内部。
 * 行注释一直延伸到行尾，所以光标停在注释末尾也算（atEnd）。
 */
function inCommentNode(
  state: EditorState,
  pos: number,
  names: string[],
  atEnd = false,
): boolean {
  let node: SyntaxNode | null = syntaxTree(state).resolveInner(pos, -1);
  for (; node; node = node.parent) {
    if (names.includes(node.name)) return node.from < pos && pos < (atEnd ? node.to + 1 : node.to);
  }
  return false;
}

/**
 * 光标是否在尚未闭合的块注释里。未闭合的块注释在语法树里是错误节点，
 * 所以除语法树外，还回溯文本找最后一个没被闭合的注释起始符。
 */
function inOpenBlockComment(
  state: EditorState,
  pos: number,
  open: string,
  close: string,
): boolean {
  if (inCommentNode(state, pos, ["BlockComment"])) return true;
  const text = state.sliceDoc(0, pos);
  const start = text.lastIndexOf(open);
  return start >= 0 && !text.slice(start + open.length).includes(close);
}

/**
 * 回车：在注释里换行时自动续上注释前缀并保留缩进，
 * 其余情况沿用 CodeMirror 默认的“换行并按语法缩进”。
 */
const enterWithComments: StateCommand = (view) => {
  const { state } = view;
  const range = state.selection.main;
  if (state.readOnly || !range.empty || state.selection.ranges.length > 1) {
    return insertNewlineAndIndent(view);
  }
  const line = state.doc.lineAt(range.from);
  const tokens = state.languageDataAt<CommentTokens>("commentTokens", line.from)[0];
  if (!tokens) return insertNewlineAndIndent(view);

  const indent = /^[ \t]*/.exec(line.text)?.[0] ?? "";
  const body = line.text.slice(indent.length); // 去掉缩进后的整行
  const offset = range.from - line.from - indent.length;
  const before = body.slice(0, offset); // 光标前
  const after = body.slice(offset); // 光标后

  let prefix: string | null = null;
  let tail = ""; // 接在前缀之后、留在光标后面的内容
  let to = range.from;
  const commentStart = tokens.line ? before.lastIndexOf(tokens.line) : -1;
  if (tokens.line && commentStart >= 0 && inCommentNode(state, range.from, ["LineComment", "Comment"], true)) {
    if (after.trim() || before.slice(commentStart + tokens.line.length).trim()) {
      prefix = `${tokens.line} `;
    } else {
      // 已有空续行（如 "// " 后直接回车）→ 去掉注释符，按普通换行处理
      const from = line.from + indent.length + commentStart;
      view.dispatch(
        state.update({ changes: { from, to: range.from }, selection: { anchor: from }, userEvent: "delete" }),
      );
      return insertNewlineAndIndent(view);
    }
  } else if (
    tokens.block &&
    (before.startsWith(tokens.block.open) || before.startsWith("*")) &&
    inOpenBlockComment(state, range.from, tokens.block.open, tokens.block.close)
  ) {
    if (/^\*\s*$/.test(before) && !after.trim()) {
      prefix = " */"; // 空的 " * " 续行 → 闭合注释
    } else if (after.trim() === tokens.block.close) {
      // "/* 注释 |*/"：把 "*/" 挪到下一行，光标停在中间的 " * " 行
      prefix = " * ";
      tail = `\n${indent} ${tokens.block.close}`;
      to = range.from + after.length;
    } else {
      prefix = " * ";
    }
  }
  if (prefix === null) return insertNewlineAndIndent(view);

  // 块注释的 "*" 与 "/*" 里的 "*" 对齐，所以比缩进多一格；上面给的块注释前缀已含这一格
  const head = `\n${indent}${prefix}`;
  view.dispatch(
    state.update({
      changes: { from: range.from, to, insert: head + tail },
      selection: { anchor: range.from + head.length },
      scrollIntoView: true,
      userEvent: "input",
    }),
  );
  return true;
};

const editKeymap = Prec.high(
  keymap.of([
    { key: "Tab", run: tabToNextStop, shift: indentLess },
    { key: "Enter", run: enterWithComments, shift: enterWithComments },
  ]),
);

export default function CodeEditor({ value, lang, onChange }: Props) {
  const { resolvedTheme } = useTheme();
  const extensions = [lang === "python" ? python() : cpp(), editKeymap];
  return (
    <CodeMirror
      value={value}
      height="100%"
      theme={resolvedTheme === "dark" ? oneDark : lightEditorTheme}
      extensions={extensions}
      onChange={onChange}
      // Tab / Enter 交给上面的 editKeymap，关掉封装库默认的“Tab 整行缩进”
      indentWithTab={false}
      basicSetup={{
        // 题目模板按 4 空格缩进。这里的 tabSize 实际设置的是缩进单位 indentUnit（默认 2 空格），
        // 不设会让回车后的新行只缩进 2 格、与上一行错位
        tabSize: 4,
        lineNumbers: true,
        highlightActiveLine: true,
        bracketMatching: true,
        closeBrackets: true,
        indentOnInput: true,
        autocompletion: true,
      }}
      style={{ height: "100%", fontSize: "14px" }}
    />
  );
}
