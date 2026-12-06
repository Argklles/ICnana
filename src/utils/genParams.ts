import type { GenField } from "../config/types";

/** 字段没填名字时的默认名：按类型给（跟 Rust 端 effective_name 保持一致） */
export function defaultFieldName(field: GenField, index: number): string {
  const name = field.name.trim();
  if (name) return name;
  switch (field.kind) {
    case "int":
      return index === 0 ? "n" : `v${index}`;
    case "ints":
      return "a";
    case "perm":
      return "p";
    case "tree":
      return "t";
    case "string":
      return "s";
    default:
      return `f${index}`;
  }
}

/** 当前结构里可以写在逐点参数里的字段名 */
export function fieldNames(fields: GenField[]): string[] {
  return fields.map((field, index) => defaultFieldName(field, index));
}

export interface ParamSuggestion {
  /** 下拉里显示的名字 */
  label: string;
  /** 插进去的片段 */
  snippet: string;
}

/** 「插入参数」下拉的候选：按当前结构生成，用户不用记语法 */
export function paramSuggestions(fields: GenField[]): ParamSuggestion[] {
  const out: ParamSuggestion[] = [];
  fields.forEach((field, index) => {
    const name = defaultFieldName(field, index);
    switch (field.kind) {
      case "int":
        out.push({ label: `${name} 的范围`, snippet: `${name}=1..10` });
        out.push({ label: `${name} 固定值`, snippet: `${name}=100000` });
        out.push({ label: `${name} 只改下界`, snippet: `${name}.lo=1` });
        out.push({ label: `${name} 只改上界`, snippet: `${name}.hi=1000` });
        break;
      case "ints":
        out.push({ label: `${name} 值域`, snippet: `${name}.val=1..1e9` });
        out.push({ label: `${name} 一行/每行`, snippet: `${name}.layout=each` });
        out.push({ label: `${name} 数量`, snippet: `${name}.cnt=n` });
        break;
      case "perm":
        out.push({ label: `${name} 一行/每行`, snippet: `${name}.layout=each` });
        out.push({ label: `${name} 数量`, snippet: `${name}.cnt=n` });
        break;
      case "tree":
        out.push({ label: `${name} 形态=链`, snippet: `${name}.shape=chain` });
        out.push({ label: `${name} 形态=菊花`, snippet: `${name}.shape=star` });
        out.push({ label: `${name} 编号从 0`, snippet: `${name}.base=0` });
        break;
      case "string":
        out.push({ label: `${name} 字符集=小写+数字`, snippet: `${name}.charset=lowernum` });
        out.push({ label: `${name} 字符集=数字`, snippet: `${name}.charset=digit` });
        break;
    }
  });
  return out;
}

/**
 * 在点「生成」之前先做一次本地校验，把错误立刻显示在输入框下面。
 *
 * 规则跟 Rust 端 apply_overrides 保持一致（那边才是真正执行的），
 * 这里只是提前提醒，不替代后端校验。
 */
export function checkParams(fields: GenField[], text: string): string | null {
  const trimmed = text.trim();
  if (!trimmed) return null;

  const names = fieldNames(fields);
  for (const token of trimmed.split(/\s+/)) {
    const eq = token.indexOf("=");
    if (eq < 0) return `「${token}」缺少等号，格式应为 名字=值`;

    const key = token.slice(0, eq);
    const value = token.slice(eq + 1).trim();
    const dot = key.indexOf(".");
    const fieldName = dot < 0 ? key : key.slice(0, dot);
    const prop = dot < 0 ? "" : key.slice(dot + 1);

    const index = names.indexOf(fieldName);
    if (index < 0) return `字段名「${fieldName}」不存在（现在的字段有：${names.join("、")}）`;
    const field = fields[index];

    switch (field.kind) {
      case "int":
        if (prop === "cnt") {
          return `「${token}」：整数字段不支持 .cnt，上界请用 ${fieldName}.hi= 或修改字段的上界表达式`;
        }
        if (prop === "lo" || prop === "hi") {
          if (!isNumber(value)) return `「${token}」：${prop} 应为单个整数（支持 1e5）`;
        } else if (prop) {
          return `「${token}」：整数只支持 ${fieldName}=值 / ${fieldName}.lo=下界 / ${fieldName}.hi=上界`;
        } else if (!isRange(value)) {
          return `「${token}」：取值格式应为 1..10 或单个整数（支持 1e5）`;
        }
        break;
      case "ints":
        if (prop === "val") {
          if (!isRange(value)) return `「${token}」：值域要写成 1..1e9`;
        } else if (prop === "layout") {
          if (value !== "line" && value !== "each") return `「${token}」：布局只能是 line 或 each`;
        } else if (prop === "cnt") {
          if (!isExpression(value)) return `「${token}」：数量应为变量或表达式（例如 n/2）`;
          const missing = unknownVariables(value, names);
          if (missing.length) return `「${token}」：变量「${missing[0]}」未定义`;
        } else {
          return `「${token}」：数组只支持 .val / .layout / .cnt`;
        }
        break;
      case "perm":
        if (prop === "layout") {
          if (value !== "line" && value !== "each") return `「${token}」：布局只能是 line 或 each`;
        } else if (prop === "cnt") {
          if (!isExpression(value)) return `「${token}」：数量应为变量或表达式`;
        } else {
          return `「${token}」：排列只支持 .layout / .cnt`;
        }
        break;
      case "tree":
        if (prop === "shape") {
          if (!["random", "chain", "star"].includes(value)) {
            return `「${token}」：树形只能是 random / chain / star`;
          }
        } else if (prop === "base") {
          if (!/^\d+$/.test(value)) return `「${token}」：编号起点要是非负整数`;
        } else if (prop === "cnt") {
          if (!isExpression(value)) return `「${token}」：数量应为变量或表达式`;
        } else {
          return `「${token}」：树只支持 .shape / .base / .cnt`;
        }
        break;
      case "string":
        if (prop === "charset") {
          if (!["lower", "upper", "digit", "lowernum", "alnum"].includes(value)) {
            return `「${token}」：字符集只能是 lower / upper / digit / lowernum / alnum`;
          }
        } else if (prop === "cnt") {
          if (!isExpression(value)) return `「${token}」：长度应为变量或表达式`;
        } else {
          return `「${token}」：字符串只支持 .charset / .cnt`;
        }
        break;
    }
  }

  return null;
}

function isRange(text: string): boolean {
  const parts = text.split("..");
  if (parts.length > 2) return false;
  return parts.every((part) => isNumber(part));
}

function isNumber(text: string): boolean {
  return /^\d+(\.\d+)?([eE][+-]?\d+)?$/.test(text.trim());
}

/** 变量名，或者关于变量的式子（+ - * / 括号、min/max） */
function isExpression(text: string): boolean {
  const trimmed = text.trim();
  if (!trimmed) return false;
  return /^[A-Za-z0-9_+\-*/\s(),]+$/.test(trimmed) && /[A-Za-z0-9_]/.test(trimmed);
}

/** 式子里用到的变量是否都定义过（min/max 不算变量） */
export function unknownVariables(text: string, known: string[]): string[] {
  const words = text.match(/[A-Za-z_][A-Za-z0-9_]*/g) ?? [];
  return words.filter((word) => word !== "min" && word !== "max" && !known.includes(word));
}

export function isIdentifier(text: string): boolean {
  return /^[A-Za-z_][A-Za-z0-9_]*$/.test(text.trim());
}
