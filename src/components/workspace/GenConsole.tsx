import { useEffect, useRef } from "react";

import type { GenController, GenLog } from "../../hooks/useGen";

const COLORS: Record<GenLog["kind"], string> = {
  info: "#9aa4b2",
  ok: "#5fd89a",
  err: "#ff9b93",
  in: "#8ab4f8",
  out: "#c9d1d9",
};

/** 终端最小 / 最大高度（拖动调节时的夹取范围） */
const MIN_HEIGHT = 80;
const MAX_HEIGHT = () => Math.round(window.innerHeight * 0.75);

/** 测试点生成页底部的终端：生成日志 + 试跑出来的数据，上边缘可以拖动改高度 */
export default function GenConsole({
  gen,
  height = 180,
  onResizeHeight,
  showPreview = true,
  fill = false,
}: {
  gen: GenController;
  /** 固定高度；fill=true 时忽略它、撑满父容器 */
  height?: number;
  onResizeHeight?: (next: number) => void;
  /** 是否显示「试跑一组」（对拍页不需要） */
  showPreview?: boolean;
  /** 撑满父容器（对拍页用） */
  fill?: boolean;
}) {
  const logs: GenLog[] = gen.logs ?? [];
  const bodyRef = useRef<HTMLDivElement | null>(null);
  const dragRef = useRef<{ startY: number; startHeight: number } | null>(null);

  // 往上拖 = 变高
  const startDrag = (e: React.MouseEvent) => {
    if (!onResizeHeight) return;
    e.preventDefault();
    dragRef.current = { startY: e.clientY, startHeight: height };

    const move = (ev: MouseEvent) => {
      const drag = dragRef.current;
      if (!drag) return;
      const next = drag.startHeight + (drag.startY - ev.clientY);
      onResizeHeight(Math.min(Math.max(MIN_HEIGHT, next), MAX_HEIGHT()));
    };
    const up = () => {
      dragRef.current = null;
      window.removeEventListener("mousemove", move);
      window.removeEventListener("mouseup", up);
    };
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", up);
  };

  // 新日志：滚到底
  useEffect(() => {
    const body = bodyRef.current;
    if (body) body.scrollTop = body.scrollHeight;
  }, [logs.length]);

  return (
    <div
      style={{
        height: fill ? "100%" : height,
        flexShrink: fill ? 1 : 0,
        display: "flex",
        flexDirection: "column",
        borderTop: "1px solid var(--border)",
        background: "rgba(0,0,0,0.35)",
      }}
    >
      {/* 拖动条：往上拉变高 */}
      <div
        onMouseDown={startDrag}
        title="拖动调节高度"
        style={{
          height: 5,
          flexShrink: 0,
          cursor: "row-resize",
          background: "rgba(255,255,255,0.06)",
        }}
      />

      <div
        style={{
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "4px 10px",
          borderBottom: "1px solid var(--border)",
          flexShrink: 0,
        }}
      >
        <span style={{ fontSize: 11, color: "var(--text-dim)", fontWeight: 600 }}>终端</span>
        {showPreview && (
          <button
            className="ghost-btn"
            style={{ padding: "1px 8px", fontSize: 11 }}
            title="只造第一组，把输入显示在这里"
            onClick={() => void gen.preview()}
          >
            试跑一组
          </button>
        )}
        <button
          className="ghost-btn"
          style={{ padding: "1px 8px", fontSize: 11, marginLeft: "auto" }}
          onClick={gen.clearLogs}
        >
          清空
        </button>
      </div>

      <div
        ref={bodyRef}
        style={{
          flex: 1,
          minHeight: 0,
          overflowY: "auto",
          padding: "6px 10px",
          fontFamily: "ui-monospace, Consolas, monospace",
          fontSize: 11,
          lineHeight: 1.55,
          whiteSpace: "pre-wrap",
          wordBreak: "break-word",
        }}
      >
        {logs.length === 0 ? (
          <span style={{ color: "#5c6470" }}>
            点「生成」会在这里打印进度；点「试跑一组」可以只看第一组数据长什么样。
          </span>
        ) : (
          logs.map((line, index) => {
            const prefix = line.kind === "in" ? "> " : line.kind === "out" ? "< " : "";
            return (
              <div key={index} style={{ color: COLORS[line.kind], display: "flex" }}>
                {prefix && (
                  // 前缀不参与框选：复制出来只有数据，不带 <>
                  <span style={{ userSelect: "none", WebkitUserSelect: "none", flexShrink: 0 }}>{prefix}</span>
                )}
                <span style={{ minWidth: 0 }}>{line.text}</span>
              </div>
            );
          })
        )}
      </div>
    </div>
  );
}
