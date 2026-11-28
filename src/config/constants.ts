//存放一些静态常量

export const DEFAULT_TEMPLATE = `// 开始编写你的代码喵！！
#include <bits/stdc++.h>
using namespace std;

typedef long long ll;

int main() {
  ios::sync_with_stdio(false);
  cin.tie(nullptr);

  return 0;
}`;

// src/config/constants.ts
import { CompileSettings, Favorite } from "./types";

// ── 编译环境默认值 ────────────────────────────────────────
// c++17 是现在的主流档位；O2 对齐评测机；静态链接避免缺 DLL。
export const DEFAULT_COMPILE_SETTINGS: CompileSettings = {
  std: "c++17",
  opt: "O2",
  staticLink: true,
  marchNative: false,
};

// 默认外观
export const DEFAULT_APPEARANCE = {
  bgImage: "",
  bgOpacity: 1,
  baseGradient: false,
  scrim: 0.28,
  glassColor: "#0d0d14",
  glassGradient: false,
  glassColor2: "#f78fb3",
  glassAlpha: 0.60,
  glassBlur: 12,
  glassFidelity: 0.55,
  radius: 10,
  /* 顺序：左上 右上 右下 左下，true = 直角 */
  // 左侧栏贴窗口左边，默认左上/左下是直角；右侧栏同理
  leftSquare: [true, false, false, true],
  rightSquare: [false, true, true, false],
  titlebarAlpha: 0.35,
  titlebarColor: "#0d0d14",
  titlebarBlur: 12,
  blue: "#6ea8fe",
  pink: "#f78fb3",
};

/** 内置预设：纯黑无背景 */
export const BUILTIN_PRESETS = [
  { id: "default", name: "默认（纯黑）", builtin: true, appearance: DEFAULT_APPEARANCE },
];

/** 代码配色方案 */
export type CodeTheme = "contrast" | "soft" | "mono";
export const CODE_THEME_CHOICES: { key: CodeTheme; label: string }[] = [
  { key: "contrast", label: "高对比" },
  { key: "soft", label: "柔和" },
  { key: "mono", label: "单色" },
];
export const DEFAULT_CODE_THEME: CodeTheme = "contrast";
/** 代码文字描边强度 0–1，壁纸越花越需要 */
export const DEFAULT_CODE_SHADOW = 0.75;

/** 终端（手动对答控制台）配色：输入 / 输出 / 系统提示 */
export const DEFAULT_TERMINAL_COLORS = {
  input: "#8fd9ff",
  output: "#e8eef7",
  system: "#9aa0b4",
};
export type TerminalColors = typeof DEFAULT_TERMINAL_COLORS;

/** 玻璃颜色的预设色板 */
export const GLASS_PRESETS = ["#ffffff", "#0a0a12", "#4dd0e1", "#f78fb3", "#ffb74d", "#ef5350"];

// 切换 代码/题面/交互器 的快捷键预设
export const TAB_SHORTCUTS = [
  { key: "alt-arrow", label: "Alt + ← / →" },
  { key: "alt-number", label: "Alt + 1 / 2 / 3" },
  { key: "ctrl-tab", label: "Ctrl + Tab" },
  { key: "off", label: "关闭" },
] as const;

export type TabShortcut = (typeof TAB_SHORTCUTS)[number]["key"];

export const DEFAULT_TAB_SHORTCUT: TabShortcut = "alt-arrow";

// 内置收藏夹的固定 id，与后端 collections.rs 的 FAVORITES_ID 保持一致
export const FAVORITES_ID = "favorites";

export const STD_CHOICES = ["c++14", "c++17", "c++20", "c++23"];

/** 并行用例数（后端还会夹到 [1, min(核数, 8)]） */
export const CONCURRENCY_CHOICES = [1, 2, 4, 6, 8];
export const DEFAULT_CONCURRENCY = 4;
export const OPT_CHOICES = ["O0", "O1", "O2", "O3"];

// 默认收藏夹
export const DEFAULT_FAVORITES: Favorite[] = [
  { name: "Codeforces", url: "https://codeforces.com/problemset" },
  { name: "洛谷", url: "https://www.luogu.com.cn/problem/list" },
  { name: "AtCoder", url: "https://atcoder.jp/contests/" }
];
/** 默认走 DeepSeek（OpenAI 兼容）。换别家只改 baseUrl / model 即可 */
export const DEFAULT_AI_CONFIG = {
  baseUrl: "https://api.deepseek.com/v1",
  model: "deepseek-chat",
  apiKey: "",
  // 默认关：内置解析器够用、免费、离线可跑；想更抗页面改版再打开
  parseStatements: false,
};

/** 可翻译的目标语言 */
export const TRANSLATE_LANGS = [
  { key: "简体中文", label: "中文" },
  { key: "English", label: "English" },
] as const;

/** 生成器骨架（testlib 写法）：规模自己定，需要外部调就用附加参数 */
export const DEFAULT_GEN_CODE = `#include "testlib.h"

int main(int argc, char* argv[]) {
    registerGen(argc, argv, 1);

    // 规模自己定；想从「范围表」的附加参数里调，就用 opt<int>("n", 默认值)
    int nmax = opt<int>("nmax", 100);
    int n = rnd.next(1, nmax);

    println(n);
    for (int i = 0; i < n; ++i)
        println(rnd.next(1, (int)1e9));

    return 0;
}
`;

/** 校验器骨架：不合法就 fail，合法读完要 readEof() */
export const DEFAULT_VALIDATOR_CODE = `#include "testlib.h"

int main(int argc, char* argv[]) {
    registerValidation(argc, argv);

    // 按题目的输入格式校验，范围写死题目给出的上下界
    int n = inf.readInt(1, 100000, "n");
    inf.readEoln();
    for (int i = 0; i < n; ++i) {
        inf.readInt(1, 1000000000, "a_i");
        if (i + 1 < n) inf.readSpace(); else inf.readEoln();
    }
    inf.readEof();

    return 0;
}
`;

/** 标程骨架：普通程序，读输入算答案 */
export const DEFAULT_STD_CODE = `#include <bits/stdc++.h>
using namespace std;

int main() {
    ios::sync_with_stdio(false);
    cin.tie(nullptr);

    int n;
    cin >> n;
    // 按题意算答案
    cout << n << '\n';

    return 0;
}
`;

/** 表单模式的默认输入结构：一个 n，然后 n 个整数 */
export const DEFAULT_GEN_FIELDS = [
  { kind: "int" as const, name: "n", countFrom: "", min: 1, max: 100, layout: "line" as const, shape: "random", charset: "lower", base: 1, intBound: "custom" as const },
  { kind: "ints" as const, name: "", countFrom: "n", min: 1, max: 1_000_000_000, layout: "line" as const, shape: "random", charset: "lower", base: 1, intBound: "custom" as const },
];
