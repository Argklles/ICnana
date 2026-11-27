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
  /** AI 译文（没有就是空串） */
  translated?: string;
  translateLang?: string;
  translating?: boolean;
  onTranslate?: (lang: string) => void | Promise<void>;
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
  const fence = /```[^\n]*\n([\s\S]*?)```/g;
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

export default function ProblemTab({
  markdown,
  loading,
  active,
  onImportMarkdown,
  onImportSamples,
  translated,
  translateLang,
  translating,
  onTranslate,
}: ProblemTabProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const fileRef = useRef<HTMLInputElement | null>(null);
  const [copied, setCopied] = useState<number | null>(null);
  const [showOriginal, setShowOriginal] = useState(false);
  const [translateError, setTranslateError] = useState("");

  // 切到新题目/新译文时回到译文视图
  useEffect(() => {
    setShowOriginal(false);
    setTranslateError("");
  }, [translated, markdown]);

  const hasTranslation = !!translated;
  const displayMarkdown = hasTranslation && !showOriginal ? translated! : markdown;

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
          pre: ({ node, children, ...props }: any) => (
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
                复制
              </button>
              <pre {...props}>{children}</pre>
            </div>
          ),
          // react-markdown v9+ 不再传 inline：靠 className 判断是不是代码块
          code: ({ node, className, children, ...props }: any) => {
            const isBlock = typeof className === "string" && className.includes("language-");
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
              onClick={() => onImportSamples(pairs)}
              title="把题面里成对的代码块当作输入/输出样例"
            >
              导入样例（{pairs.length} 对）
            </button>
          )}
          {onTranslate &&
            TRANSLATE_LANGS.map((lang) => (
              <button
                key={lang.key}
                type="button"
                className="problem-tab-btn"
                disabled={translating}
                onClick={async () => {
                  setTranslateError("");
                  try {
                    await onTranslate(lang.key);
                  } catch (e) {
                    setTranslateError(String(e));
                  }
                }}
                title={`用 AI 把题面翻译成${lang.label}`}
              >
                {translating ? "翻译中…" : `翻译成${lang.label}`}
              </button>
            ))}

          {hasTranslation && (
            <button
              type="button"
              className="problem-tab-btn"
              onClick={() => setShowOriginal((v) => !v)}
            >
              {showOriginal ? `看译文（${translateLang}）` : "看原文"}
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
