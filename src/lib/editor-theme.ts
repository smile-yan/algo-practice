import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import type { Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { tags } from "@lezer/highlight";

// One Light（One Dark 的浅色版）配色，标签分组与 oneDark 一一对应
const ivory = "#383a42", // 默认前景
  stone = "#a0a1a7", // 注释、行号
  violet = "#a626a4", // 关键字
  coral = "#e45649", // 变量名
  malibu = "#4078f2", // 函数名
  whiskey = "#986801", // 常量、数字
  chalky = "#c18401", // 类型名
  cyan = "#0184bc", // 运算符
  sage = "#50a14f", // 字符串
  background = "#fafafa", // 比 --bg 略灰，区分编辑区
  panelBackground = "#f0f0f1", // 搜索栏、补全提示
  highlightBackground = "#ededf0", // 当前行、选中项
  border = "#c8c8cc",
  selection = "#e5e5e6",
  cursor = "#526fff";

const oneLightTheme = EditorView.theme(
  {
    "&": {
      color: ivory,
      backgroundColor: background,
    },
    ".cm-content": {
      caretColor: cursor,
    },
    ".cm-cursor, .cm-dropCursor": { borderLeftColor: cursor },
    "&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground, .cm-content ::selection": { backgroundColor: selection },
    ".cm-panels": {
      backgroundColor: panelBackground,
      color: ivory,
    },
    ".cm-panels.cm-panels-top": { borderBottom: `2px solid ${border}` },
    ".cm-panels.cm-panels-bottom": { borderTop: `2px solid ${border}` },
    ".cm-searchMatch": {
      backgroundColor: "#d5e3ff",
      outline: "1px solid #9db8f5",
    },
    ".cm-searchMatch.cm-searchMatch-selected": {
      backgroundColor: "#c3d5ff",
    },
    ".cm-activeLine": { backgroundColor: "#f2f2f3" },
    ".cm-selectionMatch": { backgroundColor: "#ebebee" },
    "&.cm-focused .cm-matchingBracket, &.cm-focused .cm-nonmatchingBracket": {
      backgroundColor: "#cfe1ff",
    },
    ".cm-gutters": {
      backgroundColor: background,
      color: stone,
      border: "none",
    },
    ".cm-activeLineGutter": {
      backgroundColor: highlightBackground,
    },
    ".cm-foldPlaceholder": {
      backgroundColor: "transparent",
      border: "none",
      color: stone,
    },
    ".cm-tooltip": {
      border: `1px solid ${border}`,
      backgroundColor: "#ffffff",
    },
    ".cm-tooltip .cm-tooltip-arrow:before": {
      borderTopColor: "transparent",
      borderBottomColor: "transparent",
    },
    ".cm-tooltip .cm-tooltip-arrow:after": {
      borderTopColor: "#ffffff",
      borderBottomColor: "#ffffff",
    },
    ".cm-tooltip-autocomplete": {
      "& > ul > li[aria-selected]": {
        backgroundColor: highlightBackground,
        color: ivory,
      },
    },
  },
  { dark: false },
);

const oneLightHighlightStyle = HighlightStyle.define([
  { tag: tags.keyword, color: violet },
  { tag: [tags.name, tags.deleted, tags.character, tags.propertyName, tags.macroName], color: coral },
  { tag: [tags.function(tags.variableName), tags.labelName], color: malibu },
  { tag: [tags.color, tags.constant(tags.name), tags.standard(tags.name)], color: whiskey },
  { tag: [tags.definition(tags.name), tags.separator], color: ivory },
  { tag: [tags.typeName, tags.className, tags.number, tags.changed, tags.annotation, tags.modifier, tags.self, tags.namespace], color: chalky },
  { tag: [tags.operator, tags.operatorKeyword, tags.url, tags.escape, tags.regexp, tags.link, tags.special(tags.string)], color: cyan },
  { tag: [tags.meta, tags.comment], color: stone },
  { tag: [tags.atom, tags.bool, tags.special(tags.variableName)], color: whiskey },
  { tag: [tags.processingInstruction, tags.string, tags.inserted], color: sage },
  // 白底上不能用白字，改成红底白字
  { tag: tags.invalid, color: "#ffffff", backgroundColor: coral },
]);

/** 浅色模式的编辑器主题；深色模式用 @codemirror/theme-one-dark 的 oneDark */
export const lightEditorTheme: Extension = [
  oneLightTheme,
  syntaxHighlighting(oneLightHighlightStyle),
];
