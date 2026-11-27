import React from "react";
import { TerminalColors } from "../../../config/constants";
import { ConsoleSeg } from "./types";

interface ManualModeProps {
  consoleRef: React.RefObject<HTMLDivElement | null>;
  consoleSegs: ConsoleSeg[];
  terminalColors: TerminalColors;
  manualInput: string;
  setManualInput: (text: string) => void;
  manualSession: string | null;
  manualStarting: boolean;
  sendManualInput: () => void;
  startManualInteraction: () => void;
  stopManualInteraction: () => void;
  handleConsoleCopy: (e: React.ClipboardEvent<HTMLDivElement>) => void;
}

/**
 * 「手动对答」模式：程序输出实时显示，用户手敲输入扮演交互器。
 * 没有提供交互器的交互题（Codeforces 一类）用它自测。
 */
export default function ManualMode({
  consoleRef,
  consoleSegs,
  terminalColors,
  manualInput,
  setManualInput,
  manualSession,
  manualStarting,
  sendManualInput,
  startManualInteraction,
  stopManualInteraction,
  handleConsoleCopy,
}: ManualModeProps) {
  return (
  <div style={{ flex: 1, minHeight: 0, display: "flex", flexDirection: "column" }}>
    <div ref={consoleRef} className="console-body" onCopy={handleConsoleCopy} style={{ flex: 1, overflowY: "auto", background: "transparent", padding: "10px 12px" }}>
      <div style={{ fontSize: "12px", lineHeight: 1.55, color: "#c9d1d9", whiteSpace: "pre-wrap", fontFamily: "ui-monospace, Consolas, monospace" }}>
        {consoleSegs.length === 0 ? (
          <span style={{ color: "#5c6470" }}>
            点下面的「开始」把选手程序跑起来，然后在这里手敲交互器该说的话。{"\n"}
            没有提供交互器的交互题（Codeforces 一类）用这个模式自测。{"\n\n"}
            <span style={{ color: "#8ab4f8" }}>{"<"} 你发给程序的输入</span>{"    "}
            <span style={{ color: "#c9d1d9" }}>{">"} 程序的输出</span>
          </span>
        ) : (
          consoleSegs.map((seg, i) => {
            if (seg.kind === "sys") {
              return <div key={i} style={{ color: terminalColors.system }}>{seg.text}</div>;
            }
            if (seg.kind === "in") {
              // 一次可能粘贴多行，逐行加前缀
              return seg.text.split("\n").map((line, j) =>
                <div key={`${i}-${j}`} style={{ display: "flex", color: terminalColors.input }}>
                  <span style={{ width: 14, flexShrink: 0, userSelect: "none", WebkitUserSelect: "none", pointerEvents: "none" }}>{"<"}</span>
                  <span style={{ whiteSpace: "pre-wrap", wordBreak: "break-word" }}>{line}</span>
                </div>
              );
            }
            return seg.text.split("\n").map((line, j) =>
              line === "" && j === seg.text.split("\n").length - 1
                ? null
                : <div key={`${i}-${j}`} style={{ display: "flex", color: terminalColors.output }}>
                    <span style={{ width: 14, flexShrink: 0, userSelect: "none", WebkitUserSelect: "none", pointerEvents: "none" }}>{">"}</span>
                    <span style={{ whiteSpace: "pre-wrap", wordBreak: "break-word" }}>{line}</span>
                  </div>
            );
          })
        )}
      </div>
    </div>
    <div style={{ display: "flex", gap: "6px", padding: "8px 12px", borderTop: "1px solid var(--border)", background: "transparent" }}>
      <textarea
        value={manualInput}
        onChange={e => setManualInput(e.target.value)}
        onKeyDown={e => {
          // 单行内容直接回车发；多行内容用 Ctrl/Cmd + Enter 发
          if (e.key === "Enter" && (e.ctrlKey || e.metaKey || !manualInput.includes("\n"))) {
            e.preventDefault();
            sendManualInput();
          }
        }}
        rows={2}
        placeholder="要发给程序的内容，可多行；回车发送，Ctrl+Enter 也可"
        style={{ flex: 1, minWidth: 0, background: "var(--bg-input)", border: "1px solid var(--border)", borderRadius: "6px", color: "var(--text)", padding: "6px 8px", fontSize: "12px", outline: "none", resize: "vertical", fontFamily: "ui-monospace, Consolas, monospace" }}
      />
      <button
        onClick={sendManualInput}
        disabled={!manualSession}
        className="ghost-btn"
        style={{ opacity: manualSession ? 1 : 0.45, cursor: manualSession ? "pointer" : "not-allowed" }}
      >
        发送
      </button>
      {manualSession ? (
        <button onClick={stopManualInteraction} className="ghost-btn" style={{ color: "#ff9b93", borderColor: "rgba(255,86,87,0.45)" }}>
          停止
        </button>
      ) : (
        <button
          onClick={startManualInteraction}
          disabled={manualStarting}
          className="ghost-btn"
          style={{ color: "var(--accent-blue)", borderColor: "rgba(110,168,254,0.45)", fontWeight: 700, opacity: manualStarting ? 0.6 : 1, cursor: manualStarting ? "wait" : "pointer" }}
        >
          {manualStarting ? "启动中…" : "开始"}
        </button>
      )}
    </div>
  </div>
  );
}
