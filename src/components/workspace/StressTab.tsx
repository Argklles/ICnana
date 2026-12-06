import { useEffect, useRef, useState, type CSSProperties } from "react";

import type { GenController } from "../../hooks/useGen";
import NumberInput from "./NumberInput";
import GenConsole from "./GenConsole";

/**
 * 「对拍」标签页：反复造小数据，拿标程和你的程序比输出。
 *
 * 数据形态直接复用「测试点生成」里的输入结构和参数规则——
 * 想跑小规模就把规则里的 n 调小，不必再配一遍。
 */
export default function StressTab({ gen, timeLimit }: { gen: GenController; timeLimit: number }) {
  // 对拍组数不超过「造几个测试点」——规则只覆盖到那一段
  const maxIterations = Math.max(1, gen.settings.count || 1);
  const [iterations, setIterations] = useState(100);
  const [limit, setLimit] = useState(timeLimit || 2000);
  const [ignoreTrailingWs, setIgnoreTrailingWs] = useState(true);

  const mismatch = gen.stressResult?.mismatch ?? null;

  const leftLines = mismatch ? splitLines(mismatch.expected) : [];
  const rightLines = mismatch ? splitLines(mismatch.actual) : [];
  const rows = mismatch ? buildDiffRows(leftLines, rightLines) : [];
  const leftCount = leftLines.length;
  const rightCount = rightLines.length;
  const firstDiff = rows.find((row) => row.kind === "diff");
  const summary = mismatch
    ? [
        leftCount === rightCount
          ? `两边都是 ${leftCount} 行`
          : `标程 ${leftCount} 行、你的 ${rightCount} 行（${
              rightCount < leftCount ? `你少了 ${leftCount - rightCount} 行` : `你多了 ${rightCount - leftCount} 行`
            }）`,
        firstDiff ? `首个差异在第 ${firstDiff.lineNo} 行` : "",
      ]
        .filter(Boolean)
        .join(" · ")
    : "";
  const firstDiffLine = firstDiff?.lineNo ?? null;

  return (
    <div style={{ display: "flex", flexDirection: "column", height: "100%", minHeight: 0 }}>
      <div
        style={{
          display: "flex",
          alignItems: "center",
          gap: 10,
          padding: "6px 10px",
          borderBottom: "1px solid var(--border)",
          flexShrink: 0,
          flexWrap: "wrap",
        }}
      >
        <button
          className="ghost-btn"
          style={{
            color: "var(--accent-blue)",
            borderColor: "rgba(110,168,254,0.45)",
            fontWeight: 700,
            opacity: gen.stressBusy ? 0.6 : 1,
          }}
          disabled={gen.stressBusy}
          onClick={() =>
            void gen.runStress({
              iterations: Math.min(iterations, maxIterations),
              timeLimitMs: limit,
              ignoreTrailingWs,
            })
          }
        >
          {gen.stressBusy ? "对拍中…" : "▶ 开始对拍"}
        </button>

        {gen.stressBusy && (
          <button className="ghost-btn" style={{ color: "#ff9b93" }} onClick={gen.cancelStress}>
            停止
          </button>
        )}

        <span style={{ fontSize: 11, color: "var(--text-faint)" }}>最多</span>
        <NumberInput
          value={Math.min(iterations, maxIterations)}
          onChange={(value) => setIterations(Math.min(value, maxIterations))}
          width={56}
          title={`不能超过「造几个测试点」（现在 ${maxIterations} 个）`}
        />
        <span style={{ fontSize: 11, color: "var(--text-faint)" }}>组（上限 {maxIterations}）</span>

        <span style={{ fontSize: 11, color: "var(--text-faint)" }}>单组时限</span>
        <NumberInput value={limit} onChange={setLimit} width={64} />
        <span style={{ fontSize: 11, color: "var(--text-faint)" }}>ms</span>

        <label
          style={{ display: "flex", alignItems: "center", gap: 4, fontSize: 11, color: "var(--text-dim)" }}
          title="对拍惯例：行末空格和末尾空行不算错"
        >
          <input
            type="checkbox"
            checked={ignoreTrailingWs}
            onChange={(e) => setIgnoreTrailingWs(e.target.checked)}
          />
          忽略行末空格
        </label>

        <span style={{ fontSize: 11, color: "var(--text-faint)", marginLeft: "auto" }}>
          数据形态用右边「测试点范围」的规则
        </span>
      </div>

      {gen.stressResult && !gen.stressResult.mismatch && !gen.stressResult.error && (
        <div style={{ padding: "6px 10px", fontSize: 11, color: gen.stressResult.cancelled ? "var(--text-dim)" : "#5fd89a" }}>
          {gen.stressResult.cancelled
            ? `已停止：跑完 ${gen.stressResult.done} 组`
            : `${gen.stressResult.done} 组全部一致（${gen.stressResult.elapsedMs} ms）`}
          {gen.stressResult.skipped > 0 && (
            <span style={{ color: "var(--text-faint)" }}>，跳过 {gen.stressResult.skipped} 组（太大或超时）</span>
          )}
        </div>
      )}

      {/* 差异现场 */}
      {mismatch && (
        <div
          style={{
            padding: "8px 10px",
            borderBottom: "1px solid var(--border)",
            flexShrink: 1,
            minHeight: 0,
            overflowY: "auto",
          }}
        >
          <div
            style={{
              display: "flex",
              alignItems: "baseline",
              gap: 10,
              marginBottom: 6,
              flexWrap: "wrap",
            }}
          >
            <span style={{ fontSize: 12, color: "#ff9b93", fontWeight: 700 }}>
              第 {mismatch.index} 组输出不一致（种子 {mismatch.seed}）
            </span>
            {summary && (
              <span style={{ fontSize: 11, color: "var(--text-dim)" }}>{summary}</span>
            )}
          </div>

          <div style={{ display: "flex", gap: 8, marginBottom: 8 }}>
            <div style={{ flex: 1, minWidth: 0 }}>
              <div style={{ fontSize: 11, color: "var(--text-faint)", marginBottom: 2 }}>输入</div>
              <pre style={{ ...boxStyle("#8ab4f8"), maxHeight: 96 }}>{clip(mismatch.input)}</pre>
            </div>
          </div>

          <div style={{ display: "flex", gap: 8 }}>
            <DiffColumn
              title={`标程输出（${leftCount} 行）`}
              rows={rows}
              side="left"
              focusLine={firstDiffLine}
            />
            <DiffColumn
              title={`你的输出（${rightCount} 行）`}
              rows={rows}
              side="right"
              focusLine={firstDiffLine}
            />
          </div>
        </div>
      )}

      <div style={{ flex: 1, minHeight: 0 }}>
        <GenConsole gen={gen} showPreview={false} height={undefined} fill />
      </div>
    </div>
  );
}

/** 差异框的统一样式 */
function boxStyle(color: string): CSSProperties {
  return {
    margin: 0,
    maxHeight: 200,
    overflow: "auto",
    background: "rgba(0,0,0,0.35)",
    border: `1px solid ${color}44`,
    borderRadius: 4,
    padding: "6px 8px",
    fontSize: 11,
    lineHeight: 1.5,
    color,
    whiteSpace: "pre-wrap",
    wordBreak: "break-all",
    fontFamily: "ui-monospace, Consolas, monospace",
  };
}

type DiffRow = {
  kind: "same" | "diff" | "collapse";
  left?: string;
  right?: string;
  lineNo: number;
  count?: number;
};

function splitLines(text: string): string[] {
  const lines = text.split("\n").map((line) => line.trimEnd());
  if (lines.length > 0 && lines[lines.length - 1] === "") lines.pop();
  return lines;
}

/**
 * 对齐两边的行：相同段太长就折叠成「共 N 行相同」，
 * 这样「几百行 67 只差几行」也能一眼看到差在第几行。
 */
function buildDiffRows(left: string[], right: string[]): DiffRow[] {
  const rows: DiffRow[] = [];
  const total = Math.max(left.length, right.length);
  const collapseThreshold = 8;

  let index = 0;
  while (index < total) {
    const same = left[index] === right[index];
    if (!same) {
      rows.push({ kind: "diff", left: left[index], right: right[index], lineNo: index + 1 });
      index += 1;
      continue;
    }

    let end = index;
    while (end < total && left[end] === right[end]) end += 1;
    const runLength = end - index;

    if (runLength <= collapseThreshold) {
      for (let k = index; k < end; k += 1) {
        rows.push({ kind: "same", left: left[k], right: right[k], lineNo: k + 1 });
      }
    } else {
      for (let k = index; k < index + 2; k += 1) {
        rows.push({ kind: "same", left: left[k], right: right[k], lineNo: k + 1 });
      }
      rows.push({ kind: "collapse", lineNo: index + 3, count: runLength - 4 });
      for (let k = end - 2; k < end; k += 1) {
        rows.push({ kind: "same", left: left[k], right: right[k], lineNo: k + 1 });
      }
    }
    index = end;
  }

  return rows;
}

/** 一栏最多渲染多少行：差异极大时避免一次塞进上万个节点 */
const MAX_DIFF_ROWS = 500;

/** 一栏 diff：行号对齐，差异行标红；首个差异自动滚进视野 */
function DiffColumn({
  title,
  rows,
  side,
  focusLine,
}: {
  title: string;
  rows: DiffRow[];
  side: "left" | "right";
  focusLine: number | null;
}) {
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const focusRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const box = scrollRef.current;
    const target = focusRef.current;
    if (!box || !target) return;
    // 只滚这一栏：scrollIntoView 会连外层容器一起滚，导致整个面板跳动
    box.scrollTop = Math.max(0, target.offsetTop - box.clientHeight / 2);
  }, [focusLine, side]);

  return (
    <div style={{ flex: 1, minWidth: 0 }}>
      <div style={{ fontSize: 11, color: "var(--text-faint)", marginBottom: 2 }}>{title}</div>
      <div ref={scrollRef} style={{ ...boxStyle("#5fd89a"), maxHeight: 240 }}>
        {rows.slice(0, MAX_DIFF_ROWS).map((row, index) => {
          if (row.kind === "collapse") {
            return (
              <div key={index} style={{ color: "#5c6470", userSelect: "none" }}>
                {`… 共 ${row.count} 行相同 …`}
              </div>
            );
          }
          const text = side === "left" ? row.left : row.right;
          const missing = text === undefined;
          const bothExist = row.left !== undefined && row.right !== undefined;
          // 只有「两边都有但内容不同」才算错；一边缺行时，有内容的那边是对的
          const color = missing
            ? "#5c6470"
            : row.kind === "diff" && bothExist
            ? "#ff9b93"
            : "#5fd89a";
          const isFocus = focusLine !== null && row.lineNo === focusLine;
          return (
            <div
              key={index}
              ref={isFocus ? focusRef : undefined}
              style={{
                display: "flex",
                gap: 6,
                color,
                background: isFocus ? "rgba(255,155,147,0.12)" : undefined,
              }}
            >
              <span
                style={{
                  width: 42,
                  flexShrink: 0,
                  textAlign: "right",
                  color: "#5c6470",
                  userSelect: "none",
                }}
              >
                {row.lineNo}
              </span>
              <span style={{ whiteSpace: "pre-wrap", wordBreak: "break-all" }}>
                {missing ? "（无这一行）" : text === "" ? " " : text}
              </span>
            </div>
          );
        })}
        {rows.length > MAX_DIFF_ROWS && (
          <div style={{ color: "#5c6470", userSelect: "none" }}>
            {`… 还有 ${rows.length - MAX_DIFF_ROWS} 行未显示 …`}
          </div>
        )}
      </div>
    </div>
  );
}

/** 现场太长会撑爆面板，留前 1200 字符 */
function clip(text: string): string {
  return text.length > 1200 ? `${text.slice(0, 1200)}\n…（截断）` : text;
}
