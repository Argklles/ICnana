import type { CSSProperties } from "react";

/**
 * 「引用变量 / 式子」输入框：右边带一个插入下拉，可以从已有变量或常用式子挑。
 *
 * 允许写表达式，比如 `n/2`、`n*(n-1)/2`、`min(n, 1000)`——
 * 题目里「k ≤ n/2」「m ≤ n(n-1)/2」这种约束很常见，只选变量不够用。
 */
export default function RefInput({
  value,
  onChange,
  variables,
  placeholder = "n/2",
  width = 110,
  style,
  title,
}: {
  value: string;
  onChange: (next: string) => void;
  /** 可插入的变量名 */
  variables: string[];
  placeholder?: string;
  width?: number | string;
  style?: CSSProperties;
  title?: string;
}) {
  const snippets = [
    ...variables.map((name) => ({ label: name, text: name })),
    { label: "n/2", text: "n/2" },
    { label: "n-1", text: "n-1" },
    { label: "n*(n-1)/2", text: "n*(n-1)/2" },
    { label: "min(n,m)", text: "min(n, m)" },
    { label: "max(n,m)", text: "max(n, m)" },
  ];

  return (
    <div style={{ display: "flex", alignItems: "center", gap: 4, flexShrink: 0 }}>
      <input
        className="form-input"
        value={value}
        placeholder={placeholder}
        title={title}
        style={{ width, flexShrink: 0, minWidth: 0, ...style }}
        onChange={(e) => onChange(e.target.value)}
      />
      <select
        className="form-select"
        value=""
        title="插入变量或常用式子"
        style={{ width: 56, flexShrink: 0 }}
        onChange={(e) => {
          const text = e.target.value;
          if (!text) return;
          const current = value.trim();
          if (!current) {
            onChange(text);
            return;
          }
          // 以运算符结尾就贴着接，否则补一个空格
          const joiner = /[+\-*/(,]$/.test(current) ? "" : " ";
          onChange(`${current}${joiner}${text}`);
        }}
      >
        <option value="">+ 插入</option>
        {snippets.map((item) => (
          <option key={item.label} value={item.text}>
            {item.label}
          </option>
        ))}
      </select>
    </div>
  );
}
