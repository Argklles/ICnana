import Editor from "@monaco-editor/react";

interface PeerModeProps {
  peerCode: string;
  setPeerCode: (code: string) => void;
  peerInput: string;
  setPeerInput: (text: string) => void;
  peerInputA: string;
  setPeerInputA: (text: string) => void;
  hasResult: boolean;
  /** Monaco 主题名（由上层根据代码配色算出来） */
  editorTheme: string;
  indentSize: number;
  /** 结果面板由外层统一渲染，这里只负责编辑区与输入 */
  resultPanel?: React.ReactNode;
}

/**
 * 通讯题的「双程序对跑」模式：
 * A 是当前打开的 main.cpp（不在这个组件里，用户在代码页写），
 * B 是这里的 peer.cpp。两个程序的私有输入也在这里填。
 */
export default function PeerMode({
  peerCode,
  setPeerCode,
  peerInput,
  setPeerInput,
  peerInputA,
  setPeerInputA,
  hasResult,
  editorTheme,
  indentSize,
  resultPanel,
}: PeerModeProps) {
  return (
    <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>
      <div style={{ flex: hasResult ? "0 0 45%" : 1, minHeight: 0 }}>
        <Editor
          height="100%"
          path="peer.cpp"
          defaultLanguage="cpp"
          theme={editorTheme}
          value={peerCode}
          onChange={(v) => setPeerCode(v || "")}
          options={{
            fontSize: 14,
            minimap: { enabled: false },
            automaticLayout: true,
            tabSize: indentSize,
            insertSpaces: true,
            padding: { top: 10 },
            cursorBlinking: "smooth",
            cursorSmoothCaretAnimation: "on",
            cursorWidth: 2,
            smoothScrolling: true,
            mouseWheelScrollSensitivity: 1.2,
            scrollbar: { vertical: "visible" },
          }}
        />
      </div>

      <div style={{ display: "flex", gap: 8, padding: "8px 10px", borderTop: "1px solid var(--border)", flexShrink: 0 }}>
        <label style={{ flex: 1, fontSize: 11, color: "var(--text-dim)" }}>
          A 的输入（留空用第一个样例）
          <textarea
            value={peerInputA}
            onChange={(e) => setPeerInputA(e.target.value)}
            placeholder="默认取样例 #1 的输入"
            style={{
              width: "100%",
              height: 54,
              marginTop: 4,
              background: "var(--bg-input)",
              color: "var(--text)",
              border: "1px solid var(--border)",
              borderRadius: 4,
              fontSize: 11,
              padding: 4,
              resize: "vertical",
            }}
          />
        </label>
        <label style={{ flex: 1, fontSize: 11, color: "var(--text-dim)" }}>
          B 的输入
          <textarea
            value={peerInput}
            onChange={(e) => setPeerInput(e.target.value)}
            placeholder="只发给 B 的数据"
            style={{
              width: "100%",
              height: 54,
              marginTop: 4,
              background: "var(--bg-input)",
              color: "var(--text)",
              border: "1px solid var(--border)",
              borderRadius: 4,
              fontSize: 11,
              padding: 4,
              resize: "vertical",
            }}
          />
        </label>
      </div>

      {resultPanel}
    </div>
  );
}
