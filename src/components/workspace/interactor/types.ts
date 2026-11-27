/** 手动对答控制台的一行：我敲的输入 / 程序输出 / 系统提示 */
export type ConsoleSeg = { kind: "in" | "out" | "sys"; text: string };
