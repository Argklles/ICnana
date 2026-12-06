import { useState, type CSSProperties } from "react";

import type { GenController } from "../../hooks/useGen";
import NumberInput from "./NumberInput";
import RefInput from "./RefInput";
import { Modal } from "../common/Modal";
import type { GenField, GenFieldKind } from "../../config/types";
import { defaultFieldName as defaultName } from "../../utils/genParams";

const labelStyle: CSSProperties = { fontSize: 11, color: "var(--text-faint)", flexShrink: 0 };

const KINDS: { key: GenFieldKind; label: string }[] = [
  { key: "int", label: "单个整数" },
  { key: "ints", label: "一串整数" },
  { key: "perm", label: "排列" },
  { key: "tree", label: "树" },
  { key: "string", label: "字符串" },
];

/** 表单模式：按顺序描述输入的每一段 */
export default function GenFields({ gen }: { gen: GenController }) {
  const [exportError, setExportError] = useState("");
  const fields = gen.settings.fields;
  // 前面已经出现的整数变量，可以被后面的字段引用当数量
  const variables = fields.map((field, i) => field.name.trim() || defaultName(field, i));

  return (
    <div style={{ height: "100%", overflowY: "auto", padding: "10px 12px" }}>
      <div style={{ fontSize: 12, color: "var(--text-dim)", marginBottom: 10, lineHeight: 1.6 }}>
        按顺序描述题目输入：每个字段对应输入里的一段。数量可以直接引用前面的变量。
      </div>

      {fields.map((field, index) => (
        <div
          key={index}
          style={{
            background: "var(--bg-elevated)",
            border: "1px solid var(--border)",
            borderRadius: 6,
            padding: "8px 10px",
            marginBottom: 8,
          }}
        >
          <div style={{ display: "flex", alignItems: "center", gap: 6, marginBottom: 6 }}>
            <span style={{ fontSize: 11, color: "var(--text-dim)", width: 24 }}>#{index + 1}</span>
            <select
              value={field.kind}
              onChange={(e) => gen.updateField(index, { kind: e.target.value as GenFieldKind })}
              className="form-select" style={{ width: 96 }}
            >
              {KINDS.map((kind) => (
                <option key={kind.key} value={kind.key}>
                  {kind.label}
                </option>
              ))}
            </select>

            <span style={labelStyle}>名字</span>
            <input
              className="form-input"
              value={field.name}
              placeholder={defaultName(field, index)}
              onChange={(e) => gen.updateField(index, { name: e.target.value })}
              style={{ width: 56 }}
              title="逐点参数用这个名字定位；留空就用默认名"
            />

            <button
              className="ghost-btn"
              title="删除这个字段"
              style={{ marginLeft: "auto", color: "#ff9b93", padding: "2px 8px" }}
              onClick={() => gen.removeField(index)}
            >
              ✕
            </button>
          </div>

          <FieldParams gen={gen} field={field} index={index} variables={variables} />
        </div>
      ))}

      <div style={{ display: "flex", gap: 6, flexWrap: "wrap", marginBottom: 10 }}>
        {KINDS.map((kind) => (
          <button key={kind.key} className="ghost-btn" onClick={() => gen.addField(kind.key)}>
            + {kind.label}
          </button>
        ))}
      </div>

      <div style={{ display: "flex", gap: 6, alignItems: "center", marginBottom: 10 }}>
        <button
          className="ghost-btn"
          title="把当前结构翻成 testlib 生成器，填进 gen.cpp（不新建文件）"
          onClick={async () => {
            try {
              await gen.exportToCode();
            } catch (e) {
              setExportError(String(e));
            }
          }}
        >
          导出成代码
        </button>
        <span style={{ fontSize: 11, color: "var(--text-faint)" }}>
          切到代码模式继续改
        </span>
      </div>

      {exportError && (
        <Modal title="无法导出：结构存在以下问题" onClose={() => setExportError("")} width={520}>
          <div style={{ whiteSpace: "pre-wrap", lineHeight: 1.9 }}>{exportError}</div>
          <div style={{ marginTop: 12, color: "rgba(255,255,255,0.55)", fontSize: 12 }}>
            这些问题会让导出的代码「能跑但数据不对」，所以先拦住。改完再点一次「导出成代码」。
          </div>
        </Modal>
      )}

      <div style={{ fontSize: 11, color: "var(--text-faint)", lineHeight: 1.7 }}>
        每个字段给个名字；「数量」引用前面的变量。<br />
        想让不同测试点长得不一样，在右边「参数规则」里写 <code>n=1..10 t.shape=chain</code>。
      </div>
    </div>
  );
}

function FieldParams({
  gen,
  field,
  index,
  variables,
}: {
  gen: GenController;
  field: GenField;
  index: number;
  variables: string[];
}) {
  if (field.kind === "int") {
    return (
      <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
        <span style={labelStyle}>取值</span>
        <select
          value={field.intBound}
          onChange={(e) => gen.updateField(index, { intBound: e.target.value as "custom" | "ref" })}
          className="form-select"
          style={{ width: 104 }}
        >
          <option value="custom">自定义范围</option>
          <option value="ref">上界写式子</option>
        </select>

        {field.intBound === "custom" && (
          <>
            <NumberInput
              value={field.min}
              onChange={(value) => gen.updateField(index, { min: value })}
              width={72}
            />
            <span style={labelStyle}>~</span>
            <NumberInput
              value={field.max}
              onChange={(value) => gen.updateField(index, { max: value })}
              width={88}
            />
          </>
        )}

        {field.intBound === "ref" && (
          <>
            <span style={labelStyle}>从</span>
            <NumberInput
              value={field.min}
              onChange={(value) => gen.updateField(index, { min: value })}
              width={56}
            />
            <span style={labelStyle}>到</span>
            <RefInput
              value={field.countFrom}
              onChange={(next) => gen.updateField(index, { countFrom: next })}
              variables={variables}
              placeholder="n/2"
              style={{ width: 96 }}
              title="上界：变量名或关于变量的式子"
            />
          </>
        )}

      </div>
    );
  }

  const countSelect = (
    <RefInput
      value={field.countFrom}
      onChange={(next) => gen.updateField(index, { countFrom: next })}
      variables={variables}
      placeholder="n（可写式子，如 n/2）"
      style={{ width: 96 }}
      title="数量：变量名或关于变量的式子"
    />
  );

  if (field.kind === "ints") {
    return (
      <div style={{ display: "flex", alignItems: "center", gap: 6, flexWrap: "wrap" }}>
        <span style={labelStyle}>数量</span>
        {countSelect}
        <span style={labelStyle}>值域</span>
        <NumberInput
          value={field.min}
          onChange={(value) => gen.updateField(index, { min: value })}
          width={76}
        />
        <span style={labelStyle}>~</span>
        <NumberInput
          value={field.max}
          onChange={(value) => gen.updateField(index, { max: value })}
          width={92}
        />
        <select
          value={field.layout}
          onChange={(e) => gen.updateField(index, { layout: e.target.value as "line" | "each" })}
          className="form-select" style={{ width: 76 }}
        >
          <option value="line">一行</option>
          <option value="each">每行一个</option>
        </select>
      </div>
    );
  }

  if (field.kind === "perm") {
    return (
      <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
        <span style={labelStyle}>长度</span>
        {countSelect}
        <select
          value={field.layout}
          onChange={(e) => gen.updateField(index, { layout: e.target.value as "line" | "each" })}
          className="form-select" style={{ width: 76 }}
        >
          <option value="line">一行</option>
          <option value="each">每行一个</option>
        </select>
      </div>
    );
  }

  if (field.kind === "tree") {
    return (
      <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
        <span style={labelStyle}>点数</span>
        {countSelect}
        <span style={labelStyle}>形态</span>
        <select
          value={field.shape}
          onChange={(e) => gen.updateField(index, { shape: e.target.value })}
          className="form-select" style={{ width: 88 }}
        >
          <option value="random">随机树</option>
          <option value="chain">链</option>
          <option value="star">菊花</option>
        </select>
        <span style={labelStyle}>编号从</span>
        <NumberInput
          value={field.base}
          onChange={(value) => gen.updateField(index, { base: value })}
          width={48}
          title="多数题从 1 开始；有的题点编号是 0..n-1"
        />

      </div>
    );
  }

  return (
    <div style={{ display: "flex", alignItems: "center", gap: 6 }}>
      <span style={labelStyle}>长度</span>
      {countSelect}
      <span style={labelStyle}>字符集</span>
      <select
        value={field.charset}
        onChange={(e) => gen.updateField(index, { charset: e.target.value })}
        className="form-select" style={{ width: 96 }}
      >
        <option value="lower">小写字母</option>
        <option value="upper">大写字母</option>
        <option value="digit">数字</option>
        <option value="lowernum">小写+数字</option>
        <option value="alnum">大小写+数字</option>
      </select>
    </div>
  );
}
