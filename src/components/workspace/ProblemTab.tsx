import { useEffect, useMemo, useRef, useState } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import remarkMath from "remark-math";
import rehypeKatex from "rehype-katex";
import rehypeRaw from "rehype-raw";
import rehypeSanitize, { defaultSchema } from "rehype-sanitize";
import renderMathInElement from "katex/contrib/auto-render";
import "katex/dist/katex.min.css";
import { TRANSLATE_LANGS } from "../../config/constants";

/**
 * 题面渲染页。
 *
 * 单独一个文件是为了让 react-markdown / remark-math / katex 这些
 * 大依赖能被 Vite 拆成独立 chunk——不看题面的用户就不用下载它们。
 *
 * 插件分工：
 *   remark-gfm      表格、删除线、任务列表（洛谷 / CF 题面大量用表格）
 *   remark-math     $...$ / $$...$$ → math 节点
 *   rehype-raw      题面里的原始 HTML（<sup>、<br>、<table> 之类）按 HTML 解析
 *   rehype-sanitize 清掉脚本标签和事件属性：题面来自外部网页，不能全信
 *   rehype-katex    把 math 节点交给 KaTeX 渲染
 *
 * KaTeX 的样式从 npm 包本地引入，不再走 CDN，断网也能看题面。
 */
export interface SamplePair {
  input: string;
  output: string;
}

interface ProblemTabProps {
  markdown: string;
  /** 正在从磁盘读题面（用于区分「加载中」和「确实没题面」） */
  loading?: boolean;
  /** 是否允许导入 / 有题目打开 */
  active?: boolean;
  onImportMarkdown?: (content: string) => void | Promise<void>;
  onImportSamples?: (pairs: SamplePair[]) => void | Promise<void>;
  /** 各语言的译文：{ "简体中文": "...", "English": "..." } */
  translations?: Record<string, string>;
  translateLang?: string;
  translating?: boolean;
  onTranslate?: (lang: string, force?: boolean) => void | Promise<void>;
  /** 在已有译文之间切换（不触发翻译） */
  onSelectLang?: (lang: string) => void;
  /** 用已存的原始页面重新解析（不重新抓） */
  onReparse?: () => void | Promise<void>;
}

const KATEX_DELIMITERS = [
  { left: "$$", right: "$$", display: true },
  { left: "$", right: "$", display: false },
  { left: "\\(", right: "\\)", display: false },
  { left: "\\[", right: "\\]", display: true },
];

/** 洗掉危险标签，但保留 KaTeX 和 OJ 题面常用的 class / style */
const SANITIZE_SCHEMA = {
  ...defaultSchema,
  attributes: {
    ...defaultSchema.attributes,
    span: [...(defaultSchema.attributes?.span ?? []), "className", "style", "ariaHidden"],
    div: [...(defaultSchema.attributes?.div ?? []), "className", "style"],
    code: [...(defaultSchema.attributes?.code ?? []), "className"],
    pre: [...(defaultSchema.attributes?.pre ?? []), "className"],
    table: [...(defaultSchema.attributes?.table ?? []), "className", "style"],
    th: [...(defaultSchema.attributes?.th ?? []), "className", "style", "colSpan", "rowSpan"],
    td: [...(defaultSchema.attributes?.td ?? []), "className", "style", "colSpan", "rowSpan"],
    img: [...(defaultSchema.attributes?.img ?? []), "src", "alt", "title", "width", "height"],
  },
};

/**
 * 从题面里抓「样例对」：按顺序取围栏代码块，第 1/2 个当一组输入输出。
 * 洛谷、CF、AtCoder 的题面基本都是「输入块 + 输出块」交替出现。
 */
export function extractSamplePairs(markdown: string): SamplePair[] {
  const blocks: string[] = [];
  // 只抓「裸围栏」（``` 后面直接换行）。带 info string 的（比如 ```text）
  // 是输入/输出格式说明，不是样例数据
  const fence = /```[ \t]*\n([\s\S]*?)```/g;
  let m: RegExpExecArray | null;
  while ((m = fence.exec(markdown))) blocks.push(m[1]);

  const pairs: SamplePair[] = [];
  for (let i = 0; i + 1 < blocks.length; i += 2) {
    const input = blocks[i].trimEnd();
    const output = blocks[i + 1].trimEnd();
    // 太长的块多半是代码模板/提示，不当样例
    if (input.length > 20000 || output.length > 20000) continue;
    pairs.push({ input, output });
  }
  return pairs;
}

/** hast 节点的最小结构（只用到这几个字段，没必要引整套类型） */
interface HastNode {
  type?: string;
  value?: string;
  tagName?: string;
  properties?: { className?: string[] };
  children?: HastNode[];
}

/** 把 hast 节点拍平成纯文本（代码块取原文用） */
function hastText(node: HastNode | null | undefined): string {
  if (!node) return "";
  if (node.type === "text") return node.value ?? "";
  if (Array.isArray(node.children)) return node.children.map(hastText).join("");
  return "";
}

export default function ProblemTab({
  markdown,
  loading,
  active,
  onImportMarkdown,
  onImportSamples,
  translations,
  translateLang,
  translating,
  onTranslate,
  onSelectLang,
  onReparse,
}: ProblemTabProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const fileRef = useRef<HTMLInputElement | null>(null);
  const [copied, setCopied] = useState<number | null>(null);
  const [showOriginal, setShowOriginal] = useState(false);
  const [translateError, setTranslateError] = useState("");

  const cache = translations ?? {};
  const hasAnyTranslation = Object.values(cache).some((t) => !!t);

  // 切到新题目时回到「有译文就显示译文」
  useEffect(() => {
    setShowOriginal(false);
    setTranslateError("");
  }, [markdown]);

  // 当前显示：选中的语言 → 该语言译文；否则原文
  const activeLang = translateLang && cache[translateLang] ? translateLang : "";
  const displayMarkdown = activeLang && !showOriginal ? cache[activeLang] : markdown;

  const pairs = useMemo(() => extractSamplePairs(markdown), [markdown]);

  // KaTeX auto-render：兜住 \( \) \[ \] 这些 remark-math 不认的写法
  useEffect(() => {
    const el = containerRef.current;
    if (!displayMarkdown || !el) return;
    renderMathInElement(el, { delimiters: KATEX_DELIMITERS, throwOnError: false });
  }, [displayMarkdown]);

  // 大依赖 + 长题面：只在 markdown 变了才重新渲染
  const rendered = useMemo(
    () => (
      <ReactMarkdown
        remarkPlugins={[remarkGfm, remarkMath]}
        rehypePlugins={[rehypeRaw, [rehypeSanitize, SANITIZE_SCHEMA], rehypeKatex]}
        components={{
          a: ({ node, ...props }) => (
            <a target="_blank" rel="noreferrer" {...props} />
          ),
          img: ({ node, ...props }) => (
            <img loading="lazy" style={{ maxWidth: "100%", borderRadius: 6 }} {...props} />
          ),
          // 每个代码块右上角挂个复制按钮（样例块尤其需要）
          pre: ({ node }: { node?: HastNode }) => {
            // 代码块自己取原文渲染：里面的 <code> 不再走下面的行内代码分支，
            // 否则没有 language- 的围栏块（题面里最常见）会被当成行内代码，每行一块灰底
            const raw = hastText(node);
            const codeNode = node?.children?.find((c) => c.tagName === "code");
            const langClass =
              codeNode?.properties?.className?.find?.((c: string) => c.startsWith("language-")) ?? "";
            return (
              <div className="problem-pre">
                <button
                  type="button"
                  className="problem-pre-copy"
                  onClick={(e) => {
                    const text = e.currentTarget.parentElement?.querySelector("pre")?.innerText ?? "";
                    navigator.clipboard?.writeText(text);
                    setCopied(Date.now());
                    setTimeout(() => setCopied(null), 1200);
                  }}
                >
                  {copied ? "已复制" : "复制"}
                </button>
                <pre>
                  <code className={langClass}>{raw}</code>
                </pre>
              </div>
            );
          },
          // react-markdown v9+ 不再传 inline：靠 className 判断是不是代码块
          code: ({ node, className, children, ...props }: React.ComponentProps<"code"> & { node?: HastNode }) => {
            const text = hastText(node);
            const isBlock =
              (typeof className === "string" && className.includes("language-")) || text.includes("\n");
            return isBlock ? (
              <code className={className} {...props}>
                {children}
              </code>
            ) : (
              <code className="problem-inline-code" {...props}>
                {children}
              </code>
            );
          },
        }}
      >
        {displayMarkdown}
      </ReactMarkdown>
    ),
    [displayMarkdown, copied]
  );

  const pickFile = () => fileRef.current?.click();

  return (
    <div className="problem-tab-root">
      {active && (
        <div className="problem-tab-toolbar">
          <button type="button" className="problem-tab-btn" onClick={pickFile} title="把本地 .md 当作题面导入">
            导入 Markdown
          </button>
          {pairs.length > 0 && onImportSamples && (
            <button
              type="button"
              className="problem-tab-btn"
              onClick={() => {
                const ok = window.confirm(
                  `会用题面里的 ${pairs.length} 对样例覆盖当前全部测试用例，继续吗？`
                );
                if (ok) onImportSamples?.(pairs);
              }}
              title="从题面里抓成对的代码块，覆盖当前测试用例"
            >
              导入样例（{pairs.length} 对）
            </button>
          )}
          {onTranslate &&
            TRANSLATE_LANGS.map((lang) => {
              const cached = !!cache[lang.key];
              const active = !showOriginal && translateLang === lang.key;
              return (
                <button
                  key={lang.key}
                  type="button"
                  className={`problem-tab-btn${active ? " active" : ""}`}
                  disabled={translating}
                  onClick={async () => {
                    setTranslateError("");
                    setShowOriginal(false);
                    if (cached) {
                      onSelectLang?.(lang.key); // 已翻译过：只是切显示，不花钱
                      return;
                    }
                    try {
                      await onTranslate(lang.key);
                    } catch (e) {
                      setTranslateError(String(e));
                    }
                  }}
                  title={cached ? `已缓存 question.${lang.key === "English" ? "en" : "zh"}.md` : `用 AI 把题面翻译成${lang.label}`}
                >
                  {translating ? "翻译中…" : cached ? lang.label : `翻译成${lang.label}`}
                </button>
              );
            })}

          {hasAnyTranslation && (
            <>
              <button
                type="button"
                className={`problem-tab-btn${showOriginal ? " active" : ""}`}
                onClick={() => setShowOriginal(true)}
              >
                原文
              </button>
              <button
                type="button"
                className="problem-tab-btn"
                disabled={translating}
                title="忽略缓存，重新调用一次 AI"
                onClick={async () => {
                  setTranslateError("");
                  try {
                    await onTranslate?.(translateLang || "简体中文", true);
                  } catch (e) {
                    setTranslateError(String(e));
                  }
                }}
              >
                重新翻译
              </button>
            </>
          )}

          {onReparse && (
            <button
              type="button"
              className="problem-tab-btn"
              title="用已保存的原始页面重新解析（不重新抓题）"
              onClick={async () => {
                setTranslateError("");
                try {
                  await onReparse();
                } catch (e) {
                  setTranslateError(String(e));
                }
              }}
            >
              重新解析
            </button>
          )}

          <input
            ref={fileRef}
            type="file"
            accept=".md,.markdown,.txt,text/markdown"
            style={{ display: "none" }}
            onChange={async (e) => {
              const file = e.target.files?.[0];
              e.target.value = ""; // 允许连续导入同一个文件
              if (!file) return;
              const text = await file.text();
              await onImportMarkdown?.(text);
            }}
          />
        </div>
      )}

      <div
        ref={containerRef}
        className="problem-content-root"
        style={{
          flex: 1,
          minHeight: 0,
          overflowY: "auto",
          padding: "20px 36px",
          lineHeight: 1.7,
          color: "#ddd",
          fontSize: "15px",
        }}
      >
        {translateError && (
          <div className="problem-translate-error">{translateError}</div>
        )}
        {displayMarkdown ? (
          rendered
        ) : loading ? (
          <div style={{ textAlign: "center", marginTop: "80px", color: "#666" }}>正在加载题面…</div>
        ) : (
          <div className="problem-empty">
            <div style={{ marginBottom: 8 }}>这道题还没有题面</div>
            <div style={{ fontSize: 13, color: "#666" }}>
              用上面的「导入 Markdown」选一个 .md 文件，或者从 OJ 拉取题目
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
