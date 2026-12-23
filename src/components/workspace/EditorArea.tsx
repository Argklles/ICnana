import { useState, useEffect, useRef } from "react";
import Editor, { useMonaco } from "@monaco-editor/react";
import type { Monaco } from "@monaco-editor/react";
import 'katex/dist/katex.min.css';
import { invoke } from "@tauri-apps/api/core";
import { CompileSettings, QuestionMeta, TestCase } from "../../config/types";
import type { GenController } from "../../hooks/useGen";
import GenTab from "./GenTab";
import TagPicker from "./TagPicker";
import { tagChipStyle } from "../../config/algoTags";
import { CodeTheme } from "../../config/constants";
import { COMMON_COLORS, THEME_RULES } from "../../config/codeThemes";
import { lazy, Suspense } from "react";

// 大依赖按需加载：不看题面 / 不用交互器时，这些 chunk 不会下载
const ProblemTab = lazy(() => import("./ProblemTab"));
const InteractorTab = lazy(() => import("./InteractorTab"));

/**
 * Monaco 主题：透明背景 + 预设配色 + 用户自定义色。
 *
 * 颜色表在 config/codeThemes.ts，设置页改的 tokenColors 会在这里覆盖预设。
 */
function defineEditorTheme(monaco: Monaco, tokenColors: Record<string, string>) {
  for (const name of ["contrast", "soft", "mono"]) {
    const rules = THEME_RULES[name].map((rule) => {
      const custom = tokenColors[rule.token];
      return custom ? { ...rule, foreground: custom.replace("#", "") } : rule;
    });

    monaco.editor.defineTheme(`icnana-${name}`, {
      base: "vs-dark",
      inherit: true,
      rules,
      colors: COMMON_COLORS,
    });
  }
}

interface EditorAreaProps {
  activeFile: string;
  code: string;
  setCode: (val: string) => void;
  indentSize: number;
  problemMeta: QuestionMeta | null;
  problemMarkdown: string;
  problemLoading?: boolean;
  /** 导入外部 Markdown 当题面 */
  onImportMarkdown?: (content: string) => void | Promise<void>;
  /** 把题面里的样例对批量写进 cases.json */
  onImportSamples?: (pairs: { input: string; output: string }[]) => void | Promise<void>;
  /** AI 译文与翻译动作 */
  translations?: Record<string, string>;
  translateLang?: string;
  translating?: boolean;
  onTranslate?: (lang: string, force?: boolean) => void | Promise<void>;
  onSelectLang?: (lang: string) => void;
  onReparse?: () => void | Promise<void>;
  /** 测试点生成（左栏三份代码编辑器由它供数据） */
  gen: GenController;
  /** 当前中间标签变化时通知外层（右栏据此切换「用例 / 测试点范围」） */
  onViewModeChange?: (mode: string) => void;
  /** 当前题目的算法标签（手动打） */
  tags?: string[];
  /** 保存标签后刷新工作区 */
  onSaveTags?: (tags: string[]) => void | Promise<void>;
  testCases: TestCase[];
  setProblemMeta: (meta: QuestionMeta | null) => void;
  compileSettings: CompileSettings;
  tabShortcut: string;
  codeTheme: CodeTheme;
  tokenColors: Record<string, string>;
  terminalColors: { input: string; output: string; system: string };
}

export default function EditorArea({
  activeFile,
  code,
  setCode,
  indentSize,
  problemMeta,
  problemMarkdown,
  problemLoading,
  onImportMarkdown,
  onImportSamples,
  translations,
  translateLang,
  translating,
  onTranslate,
  onSelectLang,
  onReparse,
  gen,
  onViewModeChange,
  tags = [],
  onSaveTags,
  testCases,
  setProblemMeta,
  compileSettings,
  tabShortcut,
  codeTheme,
  tokenColors,
  terminalColors,
}: EditorAreaProps) {
  
  // 1️⃣ 纯内部 UI 状态：当前是看代码还是看题目
  type ViewMode = "code" | "problem" | "interactive" | "gen";
  const [viewMode, setViewMode] = useState<ViewMode>("code");
  const [tagPickerOpen, setTagPickerOpen] = useState(false);

  // 懒加载的面板：第一次切过去才下载 chunk，之后保持挂载（display:none）
  const [problemOpened, setProblemOpened] = useState(false);
  const [interactiveOpened, setInteractiveOpened] = useState(false);
  useEffect(() => {
    if (viewMode === "problem") setProblemOpened(true);
    if (viewMode === "interactive") setInteractiveOpened(true);
  }, [viewMode]);
  const monaco = useMonaco();
  // 主编辑器的 model：切到交互器标签时不能让它去给错的 model 打波浪线
  const codeModelRef = useRef<any>(null);

  // 缩进设置变了：模型层也要更新，否则回车/缩进仍按旧宽度
  useEffect(() => {
    const model = codeModelRef.current;
    if (model && typeof model.updateOptions === "function") {
      model.updateOptions({ tabSize: indentSize, insertSpaces: true });
    }
  }, [indentSize]);

  // ── 快捷键切换 代码 / 题面 / 交互器 ──
  useEffect(() => {
    if (tabShortcut === "off") return;

    const order: ViewMode[] = ["code", "problem", "interactive", "gen"];

    const handler = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      // 只在输入框里打字时让路；Monaco 的隐藏 textarea 要放行，否则编辑器里快捷键失效
      const typing = !!target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable);
      if (typing && !target?.closest(".monaco-editor")) return;

      const go = (next: ViewMode) => {
        e.preventDefault();
        e.stopPropagation();
        setViewMode(next);
      };

      if (tabShortcut === "alt-arrow" && e.altKey && !e.ctrlKey && !e.metaKey) {
        if (e.key === "ArrowRight") go(order[(order.indexOf(viewMode) + 1) % order.length]);
        if (e.key === "ArrowLeft") go(order[(order.indexOf(viewMode) + order.length - 1) % order.length]);
      } else if (tabShortcut === "alt-number" && e.altKey && !e.ctrlKey && !e.metaKey) {
        const idx = ["1", "2", "3", "4"].indexOf(e.key);
        if (idx >= 0) go(order[idx]);
      } else if (tabShortcut === "ctrl-tab" && e.ctrlKey && e.key === "Tab") {
        go(order[(order.indexOf(viewMode) + (e.shiftKey ? order.length - 1 : 1)) % order.length]);
      }
    };

    // 捕获阶段，抢在 Monaco 自己的快捷键之前
    window.addEventListener("keydown", handler, true);
    return () => window.removeEventListener("keydown", handler, true);
  }, [tabShortcut, viewMode]);

  // 配色 / 主题注册：beforeMount 只跑一次，用 ref 保证拿到的是最新颜色
  const tokenColorsRef = useRef(tokenColors);
  tokenColorsRef.current = tokenColors;

  // 改配色、切主题、甚至切文件时都重新注册并应用一次
  // （Monaco 不会自动感知 defineTheme 的变化，切文件时也可能拿旧主题重绘）
  useEffect(() => {
    if (!monaco) return;
    defineEditorTheme(monaco, tokenColorsRef.current);
    monaco.editor.setTheme(`icnana-${codeTheme}`);
  }, [monaco, codeTheme, tokenColors, activeFile]);

  // 右栏内容跟着中间标签走（用例 ⇄ 测试点范围）
  useEffect(() => {
    onViewModeChange?.(viewMode);
  }, [viewMode, onViewModeChange]);

  // 切到交互/通信题时自动落在交互器标签页
  useEffect(() => {
    if (problemMeta?.problemType === "interactive" || problemMeta?.problemType === "communication") {
      setViewMode("interactive");
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [activeFile]);

  // 实时波浪线语法检查
  useEffect(() => {
    if (!monaco) return;
    const timer = setTimeout(async () => {
      if (!code || !code.trim() || !activeFile) return;
      try {
        const errStr = await invoke<string>("check_syntax", { filename: activeFile, code, settings: compileSettings });
        const markers: { severity: number; message: string; startLineNumber: number; startColumn: number; endLineNumber: number; endColumn: number }[] = [];
        if (errStr) {
          const lines = errStr.split("\n");
          const regex = /:(\d+):(\d+):\s*(error|warning|fatal error|错误|警告|致命错误):\s*(.*)/i;
          for (const line of lines) {
            const match = line.match(regex);
            if (match) {
              const row = parseInt(match[1]);
              const col = parseInt(match[2]);
              const isError = match[3].includes("error") || match[3].includes("错误") || match[3].includes("fatal");
              markers.push({
                severity: isError ? monaco.MarkerSeverity.Error : monaco.MarkerSeverity.Warning,
                startLineNumber: row, startColumn: col,
                endLineNumber: row, endColumn: col + 1,
                message: match[4],
              });
            }
          }
        }
        const model = codeModelRef.current ?? monaco.editor.getModels()[0];
        if (model && !model.isDisposed()) monaco.editor.setModelMarkers(model, "cpp", markers);
      } catch (e) { console.error("语法检查崩溃:", e); }
    }, 600);
    return () => clearTimeout(timer);
  }, [code, monaco, activeFile, compileSettings]);

  // 题目类型：普通 / 交互 / 通信（手动指定，拉取时按 CC 的 interactive 字段预填）
  const PROBLEM_TYPES = [
    { key: "normal", label: "普通", color: "#8b949e" },
    { key: "interactive", label: "交互", color: "#82AAFF" },
    { key: "communication", label: "通信", color: "#C3E88D" },
  ];
  const currentType = problemMeta?.problemType || "normal";

  const handleSetProblemType = async (type: string) => {
    if (!activeFile) return;
    try {
      await invoke("set_problem_type", { stem: activeFile, problemType: type });
      // problemMeta 可能为 null（本地题还没读元数据）：用默认值兜底
      setProblemMeta({
        name: problemMeta?.name ?? activeFile,
        group: problemMeta?.group ?? "",
        url: problemMeta?.url ?? "",
        timeLimit: problemMeta?.timeLimit ?? 2000,
        memoryLimit: problemMeta?.memoryLimit ?? 256,
        problemType: type,
      });
      if (type === "normal") {
        setViewMode(prev => (prev === "interactive" ? "code" : prev));
      } else {
        setViewMode("interactive");
      }
    } catch (e) {
      alert(e);
    }
  };

  const [editingLimit, setEditingLimit] = useState<"time" | "memory" | null>(null);
  const [limitDraft, setLimitDraft] = useState("");

  // 改时间 / 内存限制（失焦或回车时落盘）
  const saveLimit = async (kind: "time" | "memory", raw: string) => {
    if (!activeFile || !problemMeta) return;
    const value = Math.round(Number(raw));
    if (!Number.isFinite(value) || value <= 0) return;

    const timeLimit = kind === "time" ? value : problemMeta.timeLimit;
    const memoryLimit = kind === "memory" ? value : problemMeta.memoryLimit;
    if (timeLimit === problemMeta.timeLimit && memoryLimit === problemMeta.memoryLimit) return;

    try {
      await invoke("set_problem_limits", { stem: activeFile, timeLimit, memoryLimit });
      setProblemMeta({ ...problemMeta, timeLimit, memoryLimit });
    } catch (e) {
      alert(e);
    }
  };

  const limitInput = (kind: "time" | "memory", value: number, unit: string) => {
    if (editingLimit === kind) {
      return (
        <label style={{ display: "flex", alignItems: "center", gap: 3, fontSize: 11, color: "var(--text-faint)" }}>
          <input
            autoFocus
            value={limitDraft}
            onChange={(e) => setLimitDraft(e.target.value.replace(/[^0-9]/g, ""))}
            onFocus={(e) => e.currentTarget.select()}
            onBlur={() => {
              setEditingLimit(null);
              saveLimit(kind, limitDraft);
            }}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                setEditingLimit(null);
                saveLimit(kind, limitDraft);
              } else if (e.key === "Escape") {
                setEditingLimit(null);
              }
            }}
            style={{
              width: 42,
              background: "transparent",
              border: "none",
              borderBottom: "1px solid var(--accent-blue)",
              color: "var(--text)",
              fontSize: 11,
              textAlign: "right",
              outline: "none",
              padding: 0,
            }}
          />
          {unit}
        </label>
      );
    }

    return (
      <label style={{ display: "flex", alignItems: "center", gap: 3, fontSize: 11, color: "var(--text-faint)" }}>
        <span
          onClick={() => {
            setLimitDraft(String(value));
            setEditingLimit(kind);
          }}
          title="点击修改"
          style={{
            cursor: "text",
            borderBottom: "1px dashed rgba(255,255,255,0.20)",
            padding: "0 1px",
          }}
        >
          {value}
        </span>
        {unit}
      </label>
    );
  };

  // 交互题自测
  return (
    <div style={{ flex: 1, display: "flex", flexDirection: "column", padding: "0 8px", minWidth: 0, height: "100%" }}>
      {/* ── 中间主面板 ── */}
      <div className="center-panel ide-panel" style={{ flex: 1, display: 'flex', flexDirection: 'column', overflow: 'hidden' }}>
        
        {/* Tab 切换栏 */}
        <div className="editor-tabs">
          <button className={`editor-tab${viewMode === "code" ? " active" : ""}`} onClick={() => setViewMode("code")}>
            代码实现
          </button>
          <button className={`editor-tab${viewMode === "problem" ? " active" : ""}`} onClick={() => setViewMode("problem")}>
            题目描述
          </button>
          <button className={`editor-tab${viewMode === "interactive" ? " active" : ""}`} onClick={() => setViewMode("interactive")}>
            交互器
          </button>
          <button
            className={`editor-tab${viewMode === "gen" ? " active" : ""}`}
            onClick={() => setViewMode("gen")}
            disabled={currentType === "interactive" || currentType === "communication"}
            title={
              currentType === "interactive" || currentType === "communication"
                ? "交互题 / 通讯题有判题器，测试点不归这里管"
                : "批量造测试点，打包成 data.zip"
            }
            style={
              currentType === "interactive" || currentType === "communication"
                ? { opacity: 0.45, cursor: "not-allowed" }
                : undefined
            }
          >
            测试点生成
          </button>

          {/* 当前题目记录的算法分类：点一下改 */}
          <div style={{ display: "flex", alignItems: "center", gap: 4, marginLeft: "auto", paddingRight: 6 }}>
            {tags.map((tag) => (
              <span key={tag} style={tagChipStyle(tag)}>
                {tag}
              </span>
            ))}
            <button
              className="ghost-btn"
              style={{ padding: "0 6px", fontSize: 11, height: 18 }}
              title="记录这道题用到的算法"
              onClick={() => setTagPickerOpen(true)}
              disabled={!activeFile}
            >
              记录本题
            </button>
          </div>

          {problemMeta && (
            <div style={{ marginLeft: "auto", display: "flex", alignItems: "center", gap: 10, paddingRight: 4 }}>
              <div style={{ display: "flex", gap: 2, background: "rgba(255,255,255,0.06)", borderRadius: 7, padding: 2 }}>
                {PROBLEM_TYPES.map(t => (
                  <button
                    key={t.key}
                    onClick={() => handleSetProblemType(t.key)}
                    title={`把这题标成${t.label}题`}
                    style={{
                      background: currentType === t.key ? "rgba(255,255,255,0.18)" : "transparent",
                      color: currentType === t.key ? "#fff" : "rgba(255,255,255,0.6)",
                      border: "none", borderRadius: 6, padding: "2px 8px",
                      fontSize: 11, cursor: "pointer",
                      fontWeight: currentType === t.key ? 700 : 500,
                    }}
                  >
                    {t.label}
                  </button>
                ))}
              </div>
              {limitInput("time", problemMeta.timeLimit, "ms")}
              {limitInput("memory", problemMeta.memoryLimit, "MB")}
            </div>
          )}
        </div>

        {/* 动态内容区 */}
        <div style={{ flex: 1, overflow: 'hidden', position: 'relative' }}>
            {/* 三个面板始终挂载，只切 display：切回来时 Monaco 的撤销栈和题面滚动位置都还在 */}
            <div style={{ height: "100%", display: viewMode === "code" ? "block" : "none" }}>
              <Editor
                height="100%"
                path="main.cpp"
                defaultLanguage="cpp"
                theme={`icnana-${codeTheme}`}
                beforeMount={(m) => defineEditorTheme(m, tokenColorsRef.current)}
                value={code}
                onChange={v => setCode(v || "")}
                onMount={editor => { codeModelRef.current = editor.getModel(); }}
                options={{
                  fontSize: 16,
                  minimap: { enabled: false },
                  automaticLayout: true,
                  tabSize: indentSize,
                  insertSpaces: true,
                  // Monaco 默认会按文件内容猜缩进，覆盖 tabSize；关掉它
                  detectIndentation: false,
                  padding: { top: 10 },
                  // 和 VS Code 一致的光标手感
                  cursorBlinking: "smooth",
                  cursorSmoothCaretAnimation: "on",
                  cursorWidth: 2,
                  // 滚轮滚动做补间动画（不是性能开关，关掉会变成一格一跳）
                  smoothScrolling: true,
                  mouseWheelScrollSensitivity: 1.2,
                  scrollbar: { vertical: "visible" },
                }}
              />
            </div>
            <div style={{ height: "100%", display: viewMode === "problem" ? "block" : "none" }}>

              {problemOpened && (
                <Suspense fallback={<div style={{ padding: 24, color: "var(--text-dim)" }}>加载题面…</div>}>
                  <ProblemTab
                    markdown={problemMarkdown}
                    loading={problemLoading}
                    active={!!activeFile}
                    onImportMarkdown={onImportMarkdown}
                    onImportSamples={onImportSamples}
                    translations={translations}
                    translateLang={translateLang}
                    translating={translating}
                    onTranslate={onTranslate}
                    onSelectLang={onSelectLang}
                    onReparse={onReparse}
                  />
                </Suspense>
              )}
            </div>
            <div style={{ height: "100%", display: viewMode === "gen" ? "flex" : "none", flexDirection: "column", minHeight: 0 }}>
              <GenTab
                gen={gen}
                editorTheme={`icnana-${codeTheme}`}
                indentSize={indentSize}
                active={!!activeFile}
                timeLimit={problemMeta?.timeLimit ?? 2000}
              />
            </div>
            <div style={{ height: "100%", display: viewMode === "interactive" ? "flex" : "none", flexDirection: "column", minHeight: 0 }}>
              {interactiveOpened && (
                <Suspense fallback={<div style={{ padding: 24, color: "var(--text-dim)" }}>加载交互器…</div>}>
                  <InteractorTab
                    activeFile={activeFile}
                    code={code}
                    indentSize={indentSize}
                    problemMeta={problemMeta}
                    testCases={testCases}
                    compileSettings={compileSettings}
                    terminalColors={terminalColors}
                    editorTheme={`icnana-${codeTheme}`}
                  />
                </Suspense>
              )}
            </div>
        </div>
      </div>

      {/* 标签弹窗挂在这里：不能放进上面的面板容器，否则面板 display:none 时弹窗也看不见 */}
      {tagPickerOpen && activeFile && (
        <TagPicker
          selected={tags}
          onChange={async (next) => {
            try {
              await onSaveTags?.(next);
            } catch (e) {
              alert(`保存失败：${e}`);
            }
          }}
          onClose={() => setTagPickerOpen(false)}
        />
      )}

    </div>
  );
}