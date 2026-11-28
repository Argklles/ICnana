import { useState } from "react";
import type { GenController } from "../../hooks/useGen";
import GenHelpModal from "./GenHelpModal";
import NumberInput from "./NumberInput";
import { checkParams, paramSuggestions } from "../../utils/genParams";

interface GenPanelProps {
  gen: GenController;
}

/** 「测试点生成」标签页的右栏：范围表 + 基础种子 + 生成 */
export default function GenPanel({ gen }: GenPanelProps) {
  const { settings, progress, result, error, busy } = gen;
  const [helpOpen, setHelpOpen] = useState(false);
  const formMode = settings.mode === "form";
  const total = settings.count || 0;

  return (
    <div className="ide-panel" style={{ height: "100%", display: "flex", flexDirection: "column", minHeight: 0 }}>
      <div
        style={{
          display: "flex",
          alignItems: "center",
          gap: 8,
          padding: "8px 10px",
          borderBottom: "1px solid var(--border)",
          flexShrink: 0,
        }}
      >
        <span style={{ fontSize: 12, fontWeight: 600, color: "var(--text)" }}>测试点范围</span>
        <span style={{ fontSize: 11, color: "var(--text-faint)" }}>共 {total} 个</span>
        <label
          title="勾上才会把输入喂给标程、生成 .out"
          style={{ display: "flex", alignItems: "center", gap: 4, fontSize: 11, color: "var(--text-dim)", cursor: "pointer" }}
        >
          <input
            type="checkbox"
            checked={settings.useStd}
            onChange={(e) => gen.setUseStd(e.target.checked)}
          />
          用标程出答案
        </label>
        <button
          className="ghost-btn"
          title="表单模式与 testlib 的区别、怎么写生成器"
          style={{ padding: "2px 8px", fontSize: 11 }}
          onClick={() => setHelpOpen(true)}
        >
          说明
        </button>
        <button
          className="ghost-btn"
          style={{ marginLeft: "auto", color: "var(--accent-blue)", borderColor: "rgba(110,168,254,0.45)", fontWeight: 700 }}
          disabled={busy}
          onClick={() => void gen.generate()}
        >
          {busy ? "生成中…" : "▶ 生成"}
        </button>
      </div>

      {/* 数量 + 逐点参数规则 */}
      <div style={{ flex: 1, minHeight: 0, overflowY: "auto", padding: "8px 10px" }}>
        <div style={{ display: "flex", alignItems: "center", gap: 8, marginBottom: 10 }}>
          <span style={{ fontSize: 11, color: "var(--text-faint)" }}>造几个</span>
          <NumberInput value={settings.count} onChange={(value) => gen.setCount(value)} width={64} />
          <span style={{ fontSize: 11, color: "var(--text-faint)" }}>个测试点</span>
        </div>

        {settings.rules.map((rule, index) => (
          <div
            key={index}
            style={{
              background: "var(--bg-elevated)",
              border: "1px solid var(--border)",
              borderRadius: 6,
              padding: "6px 8px",
              marginBottom: 8,
            }}
          >
            <div style={{ display: "flex", alignItems: "center", gap: 6, marginBottom: 6 }}>
              <span style={{ fontSize: 11, color: "var(--text-dim)", width: 22 }}>#{index + 1}</span>
              <span style={{ fontSize: 11, color: "var(--text-faint)" }}>第</span>
              <NumberInput
                value={rule.from}
                onChange={(value) => gen.updateRule(index, { from: value })}
                width={52}
              />
              <span style={{ fontSize: 11, color: "var(--text-faint)" }}>~</span>
              <NumberInput
                value={rule.to}
                onChange={(value) => gen.updateRule(index, { to: value })}
                width={52}
              />
              <span style={{ fontSize: 11, color: "var(--text-faint)" }}>个</span>
              <button
                className="ghost-btn"
                title="删除这条规则"
                style={{ marginLeft: "auto", color: "#ff9b93", padding: "2px 8px" }}
                onClick={() => gen.removeRule(index)}
              >
                ✕
              </button>
            </div>

            <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
              <span style={{ fontSize: 11, color: "var(--text-faint)", flexShrink: 0 }}>参数</span>
              <input
                className="form-input"
                value={rule.args}
                placeholder={formMode ? "n=1..10 t.shape=chain" : "-nmax=1000 -shape=chain"}
                style={{ flex: 1, minWidth: 0 }}
                onChange={(e) => gen.updateRule(index, { args: e.target.value })}
              />
              {formMode && (
                <select
                  className="form-select"
                  value=""
                  title="插入一个参数片段"
                  style={{ width: 74 }}
                  onChange={(e) => {
                    const snippet = e.target.value;
                    if (!snippet) return;
                    const next = rule.args.trim() ? `${rule.args.trim()} ${snippet}` : snippet;
                    gen.updateRule(index, { args: next });
                  }}
                >
                  <option value="">+ 插入</option>
                  {paramSuggestions(settings.fields).map((item) => (
                    <option key={item.label} value={item.snippet}>
                      {item.label}
                    </option>
                  ))}
                </select>
              )}
            </div>

            {formMode && (() => {
              const error = checkParams(settings.fields, rule.args);
              if (!error) return null;
              return (
                <div style={{ fontSize: 10, color: "#ff9b93", marginTop: 4 }}>{error}</div>
              );
            })()}
          </div>
        ))}

        <button className="ghost-btn" style={{ width: "100%", marginBottom: 10 }} onClick={gen.addRule}>
          + 添加参数规则
        </button>

        <div style={{ display: "flex", alignItems: "center", gap: 8, marginBottom: 10 }}>
          <span style={{ fontSize: 11, color: "var(--text-faint)" }}>基础种子</span>
          <NumberInput
            value={settings.seedBase}
            onChange={(seed) => gen.setSeedBase(seed)}
            width={96}
            allowNegative
            title="可以填负数：不同种子的区别只在于生成出来的数据不同"
          />
          <span style={{ fontSize: 11, color: "var(--text-faint)" }}>
            第 n 个测试点 = 基础种子 + n
          </span>
        </div>

        {/* 进度 */}
        {progress && (
          <div style={{ fontSize: 11, color: "#8ab4f8", marginBottom: 8, whiteSpace: "pre-wrap" }}>
            {progress.message}
            {typeof progress.done === "number" && typeof progress.total === "number" && (
              <span style={{ color: "var(--text-faint)" }}>
                {"  "}
                {progress.done}/{progress.total}
              </span>
            )}
          </div>
        )}

        {/* 结果 */}
        {result && (
          <div
            style={{
              fontSize: 11,
              color: "#5fd89a",
              background: "rgba(80,200,120,0.10)",
              border: "1px solid rgba(80,200,120,0.30)",
              borderRadius: 6,
              padding: "8px 10px",
            }}
          >
            <div>
              {result.points} 个测试点已打包（{(result.elapsedMs / 1000).toFixed(1)}s）
            </div>
            <div style={{ color: "var(--text-dim)", marginTop: 4, wordBreak: "break-all" }}>{result.zipPath}</div>
            <div style={{ color: "var(--text-faint)", marginTop: 2, wordBreak: "break-all" }}>
              详情：{result.infoPath}
            </div>
            <button className="ghost-btn" style={{ marginTop: 6 }} onClick={() => void gen.openFolder()}>
              打开题目目录
            </button>
          </div>
        )}

        {error && (
          <div
            style={{
              fontSize: 11,
              color: "#ff9b93",
              background: "rgba(244,67,54,0.10)",
              border: "1px solid rgba(244,67,54,0.30)",
              borderRadius: 6,
              padding: "8px 10px",
              whiteSpace: "pre-wrap",
            }}
          >
            {error}
          </div>
        )}

        <div style={{ fontSize: 11, color: "var(--text-faint)", lineHeight: 1.6, marginTop: 10 }}>
          生成完会打包成 <code>data.zip</code>（第一个文件是本次生成详情），
          散落的 .in / .out 会被删掉。
          {formMode ? (
            <>
              <br />
              表单模式下输入结构在左边点选，整数的范围在每个字段里填。
            </>
          ) : (
            <>
              <br />
              生成器的额外参数（比如 <code>-shape=chain</code>）要自己用 <code>opt&lt;string&gt;</code> 读。
            </>
          )}
        </div>
      </div>

      {helpOpen && <GenHelpModal onClose={() => setHelpOpen(false)} />}
    </div>
  );
}
