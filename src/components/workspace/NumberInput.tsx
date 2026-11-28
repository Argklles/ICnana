import { useEffect, useState, type CSSProperties } from "react";

/**
 * 数字输入框：不用 `type="number"`。
 *
 * WebKitGTK 里 number 的上下箭头是原生控件，`-webkit-appearance` 关不掉；
 * 调参数时误点一下就把值改了。这里改成文本框 + 只收数字，彻底没有箭头。
 *
 * 输入过程中用一份本地草稿（text）：否则受控组件会把刚敲下的 "-" 立刻变成 0，
 * 负数就永远输不进去。
 */
export default function NumberInput({
  value,
  onChange,
  width,
  style,
  title,
  allowNegative = false,
}: {
  value: number;
  onChange: (value: number) => void;
  width?: number | string;
  style?: CSSProperties;
  title?: string;
  /** 允许负数（基础种子可以填负值） */
  allowNegative?: boolean;
}) {
  const [text, setText] = useState(String(value));

  // 外部值变了（切题目、被程序改）才同步草稿；用户正在输入时不要打断
  useEffect(() => {
    setText((prev) => (Number(prev) === value ? prev : String(value)));
  }, [value]);

  return (
    <input
      type="text"
      inputMode="numeric"
      autoComplete="off"
      title={title}
      className="form-input"
      value={text}
      style={{ width, ...style }}
      onChange={(e) => {
        const raw = e.target.value;
        // 只保留数字（另外允许一个开头的减号）：粘贴「1e9」只会剩 19
        const digits = raw.replace(/[^0-9]/g, "");
        const negative = allowNegative && raw.trimStart().startsWith("-");
        const clean = (negative ? "-" : "") + digits;

        setText(clean);
        if (clean === "" || clean === "-") {
          onChange(0);
          return;
        }
        onChange(Number(clean));
      }}
      onBlur={() => {
        // 离开时把 "-"、空串这类中间态规整回数字
        if (text === "" || text === "-") setText(String(value));
      }}
    />
  );
}
