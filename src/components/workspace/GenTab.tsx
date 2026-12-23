import { useState } from "react";
import Editor from "@monaco-editor/react";

import type { GenController } from "../../hooks/useGen";
import GenFields from "./GenFields";
import GenConsole from "./GenConsole";
import StressTab from "./StressTab";

interface GenTabProps {
  gen: GenController;
  editorTheme: string;
  indentSize: number;
  /** 没有打开题目时禁用编辑 */
  active: boolean;
  /** 题目时限，对拍默认用它 */
  timeLimit?: number;
}

type CodeKind = "gen" | "validator" | "std" | "stress";

const TABS: { key: CodeKind; label: string; hint: string }[] = [
  { key: "gen", label: "生成器", hint: "testlib：规模自己定，附加参数里可调" },
  { key: "validator", label: "校验器", hint: "可选：数据不合法就 fail" },
  { key: "std", label: "标程", hint: "可选：用输入算出 .out" },
  { key: "stress", label: "对拍", hint: "小数据反复跑：标程 vs 你的程序，第一处不同就停" },
];

/** 「测试点生成」标签页的左栏：三份代码各一个编辑器 */
export default function GenTab({ gen, editorTheme, indentSize, active, timeLimit = 2000 }: GenTabProps) {
  const [kind, setKind] = useState<CodeKind>("gen");
  // 终端高度：拖动上边缘可调
  const [consoleHeight, setConsoleHeight] = useState(180);
  const formMode = gen.settings.mode === "form";

  const code =
    kind === "gen"
      ? gen.settings.genCode
      : kind === "validator"
      ? gen.settings.validatorCode
      : gen.settings.stdCode;

  const current = TABS.find((tab) => tab.key === kind)!;
  const stdHint = !gen.settings.useStd && kind === "std";

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%", minHeight: 0 }}>
      <div
        style={{
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "6px 10px",
          borderBottom: "1px solid var(--border)",
          flexShrink: 0,
        }}
      >
        {/* 模式切换：表单 / 代码 */}
        <div style={{ display: "flex", gap: 2, background: "rgba(255,255,255,0.06)", borderRadius: 7, padding: 2 }}>
          <button
            onClick={() => gen.setMode("form")}
            style={{
              background: formMode ? "rgba(255,255,255,0.18)" : "transparent",
              color: formMode ? "#fff" : "rgba(255,255,255,0.6)",
              border: "none",
              borderRadius: 6,
              padding: "3px 10px",
              fontSize: 11,
              fontWeight: formMode ? 700 : 500,
              cursor: "pointer",
            }}
          >
            表单
          </button>
          <button
            onClick={() => gen.setMode("code")}
            style={{
              background: !formMode ? "rgba(255,255,255,0.18)" : "transparent",
              color: !formMode ? "#fff" : "rgba(255,255,255,0.6)",
              border: "none",
              borderRadius: 6,
              padding: "3px 10px",
              fontSize: 11,
              fontWeight: !formMode ? 700 : 500,
              cursor: "pointer",
            }}
          >
            代码
          </button>
        </div>

        <div
          style={{
            display: formMode ? "none" : "flex",
            gap: 2,
            background: "rgba(255,255,255,0.06)",
            borderRadius: 7,
            padding: 2,
          }}
        >
          {TABS.map((tab) => (
            <button
              key={tab.key}
              onClick={() => setKind(tab.key)}
              style={{
                background: kind === tab.key ? "rgba(255,255,255,0.18)" : "transparent",
                color: kind === tab.key ? "#fff" : "rgba(255,255,255,0.6)",
                border: "none",
                borderRadius: 6,
                padding: "3px 10px",
                fontSize: 11,
                fontWeight: kind === tab.key ? 700 : 500,
                cursor: "pointer",
              }}
            >
              {tab.label}
            </button>
          ))}
        </div>

        <span style={{ fontSize: 11, color: "var(--text-faint)", overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
          {formMode
            ? "点选输入长什么样，程序负责造数据（不用写 testlib）"
            : stdHint
            ? "还没勾「用标程出答案」——写了也不会生成 .out"
            : current.hint}
        </span>

        {kind !== "stress" && (
          <button
            className="ghost-btn"
            style={{ marginLeft: "auto", opacity: active ? 1 : 0.5 }}
            disabled={!active}
            onClick={() => void gen.save()}
          >
            保存
          </button>
        )}
      </div>

      <div style={{ flex: 1, minHeight: 0, display: kind === "stress" ? "block" : "none" }}>
        <StressTab gen={gen} timeLimit={timeLimit} />
      </div>

      <div style={{ flex: 1, minHeight: 0, display: formMode || kind === "stress" ? "none" : "block" }}>
        <Editor
          height="100%"
          path={`${kind}.cpp`}
          defaultLanguage="cpp"
          theme={editorTheme}
          value={code}
          onChange={(v) => gen.setCode(kind === "stress" ? "gen" : kind, v || "")}
          options={{
            fontSize: 14,
            minimap: { enabled: false },
            automaticLayout: true,
            tabSize: indentSize,
            insertSpaces: true,
            detectIndentation: false,
            padding: { top: 10 },
            cursorBlinking: "smooth",
            cursorSmoothCaretAnimation: "on",
            cursorWidth: 2,
            smoothScrolling: true,
            mouseWheelScrollSensitivity: 1.2,
            scrollbar: { vertical: "visible" },
            readOnly: !active,
          }}
        />
      </div>

      <div style={{ flex: 1, minHeight: 0, display: formMode && kind !== "stress" ? "block" : "none" }}>
        <GenFields gen={gen} />
      </div>

      {kind !== "stress" && (
        <GenConsole gen={gen} height={consoleHeight} onResizeHeight={setConsoleHeight} />
      )}
    </div>
  );
}
