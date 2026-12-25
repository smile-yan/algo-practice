import CodeMirror from "@uiw/react-codemirror";
import { cpp } from "@codemirror/lang-cpp";
import { python } from "@codemirror/lang-python";
import { oneDark } from "@codemirror/theme-one-dark";
import type { Lang } from "../lib/api";

interface Props {
  value: string;
  lang: Lang;
  onChange: (value: string) => void;
}

export default function CodeEditor({ value, lang, onChange }: Props) {
  const extensions = [lang === "python" ? python() : cpp()];
  return (
    <CodeMirror
      value={value}
      height="100%"
      theme={oneDark}
      extensions={extensions}
      onChange={onChange}
      basicSetup={{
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
