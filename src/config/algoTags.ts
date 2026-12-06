import type { CSSProperties } from "react";

/**
 * 算法分类表：手动记录一道题用了哪些算法。
 *
 * 只收「大算法」——一个知识点一档，不为细枝末节单开标签
 * （具体实现差异写在自己的注释里就够了）。
 *
 * 分组只决定选择面板里的归类；标签本身是扁平字符串，
 * 存进 question.json 的 `tags`，筛选按字符串比较。
 * 颜色不写死：每组占一个调色板槽位，实际颜色由主题强调色生成
 * （见 utils/themeColor.ts）。加组时把 slot 往后接一个就行。
 */
export interface TagGroup {
  group: string;
  /** 调色板槽位（1 开始），实际颜色由主题强调色生成 */
  slot: number;
  tags: string[];
}

export const TAG_GROUPS: TagGroup[] = [
  {
    group: "数据结构",
    slot: 1,
    tags: [
      "并查集",
      "树状数组",
      "线段树",
      "平衡树",
      "主席树",
      "分块",
      "莫队",
      "单调栈",
      "单调队列",
      "堆",
      "ST表",
      "树链剖分",
      "LCT",
      "可持久化",
    ],
  },
  {
    group: "图论",
    slot: 2,
    tags: [
      "最短路",
      "最小生成树",
      "拓扑排序",
      "强连通分量",
      "二分图",
      "网络流",
      "差分约束",
      "欧拉路",
      "2-SAT",
      "基环树",
      "图的连通性",
    ],
  },
  {
    group: "树上问题",
    slot: 3,
    tags: ["LCA", "树的直径", "树的重心", "树上差分", "点分治", "虚树", "树上启发式合并"],
  },
  {
    group: "动态规划",
    slot: 4,
    tags: [
      "线性DP",
      "背包",
      "区间DP",
      "树形DP",
      "状压DP",
      "数位DP",
      "概率DP",
      "插头DP",
      "计数DP",
      "DP优化",
      "单调队列优化",
      "斜率优化",
      "决策单调性",
    ],
  },
  {
    group: "字符串",
    slot: 5,
    tags: ["KMP", "Trie", "哈希", "后缀数组", "后缀自动机", "AC自动机", "Manacher"],
  },
  {
    group: "数学",
    slot: 6,
    tags: [
      "数论",
      "组合数学",
      "容斥原理",
      "生成函数",
      "多项式",
      "矩阵",
      "线性代数",
      "概率与期望",
      "博弈论",
      "整除分块",
      "线性基",
      "高斯消元",
    ],
  },
  {
    group: "计算几何",
    slot: 7,
    tags: ["向量运算", "凸包", "旋转卡壳", "半平面交", "扫描线", "圆的相关计算"],
  },
  {
    group: "搜索",
    slot: 8,
    tags: ["BFS", "DFS", "剪枝", "记忆化搜索", "meet in the middle", "模拟退火", "启发式搜索"],
  },
  {
    group: "技巧",
    slot: 9,
    tags: [
      "模拟",
      "枚举",
      "贪心",
      "二分",
      "三分",
      "双指针",
      "构造",
      "分治",
      "前缀和",
      "差分",
      "离散化",
      "位运算",
      "倍增",
      "随机化",
      "排序",
      "高精度",
      "递归",
      "递推",
      "打表",
    ],
  },
  {
    group: "其它",
    slot: 10,
    tags: ["交互题", "通讯题", "大模拟", "多线程"],
  },
];

/** 所有标签的扁平列表 */
export const ALL_TAGS: string[] = TAG_GROUPS.flatMap((group) => group.tags);

const SLOT_COUNT = TAG_GROUPS.length;

/** 标签（或组名）→ 调色板槽位；没登记过的用最后一个槽位 */
export function tagSlot(tag: string): number {
  const found = TAG_GROUPS.find((group) => group.tags.includes(tag) || group.group === tag);
  return found?.slot ?? SLOT_COUNT;
}

/** 标签 → 颜色（CSS 变量，跟主题走） */
export function tagColor(tag: string): string {
  return `var(--tag-${tagSlot(tag)})`;
}

/** 这个算法属于哪一组（找不到返回 null） */
export function groupOf(tag: string): TagGroup | null {
  return TAG_GROUPS.find((group) => group.tags.includes(tag)) ?? null;
}

/** 标签胶囊的统一样式 */
export function tagChipStyle(tag: string): CSSProperties {
  const slot = tagSlot(tag);
  return {
    display: "inline-flex",
    alignItems: "center",
    height: 16,
    padding: "0 5px",
    borderRadius: 3,
    fontSize: 10,
    lineHeight: 1,
    color: `var(--tag-${slot})`,
    background: `var(--tag-${slot}-bg)`,
    border: `1px solid var(--tag-${slot}-bd)`,
    whiteSpace: "nowrap",
  };
}
