import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { DEFAULT_GEN_CODE, DEFAULT_GEN_FIELDS } from "../config/constants";
import {
  GenField,
  GenFieldKind,
  GenRule,
  GenSettings,
  GenSummary,
  PreviewOutcome,
  StressOptions,
  StressResult,
} from "../config/types";
import { useTauriEvent } from "./useTauriEvent";

/** 终端里的一行：info 普通 / ok 成功 / err 错误 / out 生成出来的数据 */
export interface GenLog {
  kind: "info" | "ok" | "err" | "in" | "out";
  text: string;
}

export interface GenProgress {
  stage: string;
  message: string;
  done?: number;
  total?: number;
}

/** 测试点生成面板/编辑器共用的状态：放在 App 里，两栏都能拿到同一份 */
export interface GenController {
  settings: GenSettings;
  setSettings: (next: GenSettings) => void;
  /** 测试点总数 */
  setCount: (count: number) => void;
  /** 逐点参数规则 */
  addRule: () => void;
  updateRule: (index: number, patch: Partial<GenRule>) => void;
  removeRule: (index: number) => void;
  setSeedBase: (seed: number) => void;
  /** 生成器 / 校验器 / 标程源码 */
  setCode: (which: "gen" | "validator" | "std", code: string) => void;

  /** 表单模式 / 代码模式 */
  setMode: (mode: "code" | "form") => void;
  /** 是否用标程出 .out */
  setUseStd: (use: boolean) => void;
  /** 把当前输入结构翻成 testlib 代码，塞进 gen.cpp 并切到代码模式 */
  exportToCode: () => void | Promise<void>;
  /** 输入结构的增删改（表单模式） */
  addField: (kind: GenFieldKind) => void;
  updateField: (index: number, patch: Partial<GenField>) => void;
  removeField: (index: number) => void;

  busy: boolean;
  progress: GenProgress | null;
  result: GenSummary | null;
  error: string;
  generate: () => Promise<void>;
  /** 只造第一组，把数据显示在终端里 */
  preview: () => Promise<void>;
  save: () => Promise<void>;
  openFolder: () => Promise<void>;

  logs: GenLog[];
  clearLogs: () => void;

  /** 对拍：一直造小数据，标程 vs 你的程序 */
  stressResult: StressResult | null;
  stressBusy: boolean;
  runStress: (options: StressOptions) => Promise<void>;
  /** 中途停止（下一组开始时生效） */
  cancelStress: () => void;
}

function emptySettings(): GenSettings {
  return {
    genCode: DEFAULT_GEN_CODE,
    validatorCode: "",
    stdCode: "",
    seedBase: 0,
    count: 10,
    rules: [],
    mode: "form",
    fields: DEFAULT_GEN_FIELDS.map((field) => ({ ...field })),
    useStd: false,
  };
}

export function useGen(stem: string | null): GenController {
  const [settings, setSettings] = useState<GenSettings>(emptySettings);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<GenProgress | null>(null);
  const [result, setResult] = useState<GenSummary | null>(null);
  const [error, setError] = useState("");
  const [logs, setLogs] = useState<GenLog[]>([]);
  const [stressResult, setStressResult] = useState<StressResult | null>(null);
  const [stressBusy, setStressBusy] = useState(false);

  const append = useCallback((kind: GenLog["kind"], text: string) => {
    setLogs((prev) => {
      const next = [...prev, { kind, text }];
      // 终端无限增长会拖慢渲染，只留最近 400 行
      return next.length > 400 ? next.slice(next.length - 400) : next;
    });
  }, []);

  const clearLogs = useCallback(() => setLogs([]), []);

  // 切题目：读这道题存下来的生成配置
  useEffect(() => {
    setResult(null);
    setError("");
    setProgress(null);
    if (!stem) {
      setSettings(emptySettings());
      return;
    }
    let alive = true;
    invoke<GenSettings>("load_gen", { stem })
      .then((loaded) => {
        if (!alive) return;
        // 后端没存过生成器时给个骨架，省得面对空白
        setSettings({
          ...emptySettings(),
          ...loaded,
          // 老存档没有 mode 字段（反序列化成空串）：默认当表单模式
          mode: loaded.mode === "code" ? "code" : "form",
          genCode: loaded.genCode?.trim() ? loaded.genCode : DEFAULT_GEN_CODE,
          count: loaded.count || emptySettings().count,
          rules: Array.isArray(loaded.rules) ? loaded.rules : [],
          fields: loaded.fields?.length
            ? loaded.fields.map((field) => ({ ...field, intBound: field.intBound ?? "size" }))
            : emptySettings().fields,
          // 老存档没有这个字段：按「不用标程」处理
          useStd: !!loaded.useStd,
        });
      })
      .catch(() => {
        if (alive) setSettings(emptySettings());
      });
    return () => {
      alive = false;
    };
  }, [stem]);

  useTauriEvent<GenProgress>("stress-progress", (payload) => {
    if (payload.stage === "done") return;
    append(payload.stage === "skip" ? "info" : "info", payload.message);
  });

  useTauriEvent<GenProgress>("gen-progress", (payload) => {
    if (payload.stage === "done") {
      setProgress(null);
      return;
    }
    setProgress(payload);
    append(payload.stage === "failed" ? "err" : "info", payload.message);
  });

  const setCount = useCallback((count: number) => {
    // 只改数量，不自动裁剪规则：裁掉就找不回来了，越界交给生成时校验报错
    setSettings((prev) => ({ ...prev, count: Math.max(0, Math.floor(count) || 0) }));
  }, []);

  const addRule = useCallback(() => {
    setSettings((prev) => {
      // 新规则接在最后一条后面；没有规则就从头开始
      const last = prev.rules[prev.rules.length - 1];
      const from = last ? Math.min(last.to + 1, Math.max(1, prev.count)) : 1;
      const to = Math.min(prev.count, from + 4);
      return { ...prev, rules: [...prev.rules, { from, to, args: "" }] };
    });
  }, []);

  const updateRule = useCallback((index: number, patch: Partial<GenRule>) => {
    setSettings((prev) => ({
      ...prev,
      rules: prev.rules.map((rule, i) => (i === index ? { ...rule, ...patch } : rule)),
    }));
  }, []);

  const removeRule = useCallback((index: number) => {
    setSettings((prev) => ({ ...prev, rules: prev.rules.filter((_, i) => i !== index) }));
  }, []);

  const setSeedBase = useCallback((seed: number) => {
    // 负数、0 都是合法种子：只要能被复现就行
    setSettings((prev) => ({ ...prev, seedBase: Math.trunc(seed) || 0 }));
  }, []);

  const setCode = useCallback((which: "gen" | "validator" | "std", code: string) => {
    setSettings((prev) =>
      which === "gen"
        ? { ...prev, genCode: code }
        : which === "validator"
        ? { ...prev, validatorCode: code }
        : { ...prev, stdCode: code }
    );
  }, []);

  const setMode = useCallback((mode: "code" | "form") => {
    setSettings((prev) => ({ ...prev, mode }));
  }, []);

  const setUseStd = useCallback((useStd: boolean) => {
    setSettings((prev) => ({ ...prev, useStd }));
  }, []);

  const exportToCode = useCallback(async () => {
    // 交给后端渲染：模板在 Rust 那边，逻辑只写一遍。
    // 失败（结构有问题）往外抛，由界面弹窗列出所有问题。
    try {
      const code = await invoke<string>("export_gen_code", { settings });
      setSettings((prev) => ({ ...prev, genCode: code, mode: "code" }));
      append("ok", "已导出为生成器代码，可在「代码」标签页修改");
    } catch (e) {
      append("err", `导出失败：${e}`);
      throw e;
    }
  }, [settings, append]);

  const addField = useCallback((kind: GenFieldKind) => {
    setSettings((prev) => {
      const base: GenField = {
        kind,
        name: "",
        countFrom: prev.fields.filter((f) => f.kind === "int").map((f) => f.name || "n").pop() ?? "",
        min: 1,
        max: 10,
        layout: "line",
        shape: "random",
        charset: "lower",
        base: 1,
        intBound: "custom",
      };
      if (kind === "int") base.max = 100000;
      if (kind === "ints") base.max = 1_000_000_000;
      if (kind === "tree") base.shape = "random";
      return { ...prev, fields: [...prev.fields, base] };
    });
  }, []);

  const updateField = useCallback((index: number, patch: Partial<GenField>) => {
    setSettings((prev) => ({
      ...prev,
      fields: prev.fields.map((field, i) => (i === index ? { ...field, ...patch } : field)),
    }));
  }, []);

  const removeField = useCallback((index: number) => {
    setSettings((prev) => ({ ...prev, fields: prev.fields.filter((_, i) => i !== index) }));
  }, []);

  const save = useCallback(async () => {
    if (!stem) return;
    await invoke("save_gen", { stem, settings });
  }, [stem, settings]);

  const generate = useCallback(async () => {
    if (!stem || busy) return;
    setBusy(true);
    setError("");
    setResult(null);
    append("info", `开始生成（模式：${settings.mode === "form" ? "表单" : "代码"}）`);
    try {
      const summary = await invoke<GenSummary>("generate_test_data", { stem, settings });
      setResult(summary);
      append("ok", `${summary.points} 个测试点已打包 → ${summary.zipPath}（${summary.elapsedMs} ms）`);
      append("info", `生成详情在 ${summary.infoPath}（不进包，OJ 直接吃 data.zip）`);
    } catch (e) {
      setError(String(e));
      append("err", String(e));
    } finally {
      setBusy(false);
      setProgress(null);
    }
  }, [stem, settings, busy]);

  const preview = useCallback(async () => {
    if (!stem) return;
    append("info", "试跑：生成第 1 组数据");
    try {
      const result = await invoke<PreviewOutcome>("preview_generate", { stem, settings });
      // 输入用 >，标程输出用 <（跟手动对答里那套标记一致）
      for (const line of result.input.trimEnd().split("\n")) append("in", line);
      if (result.output !== null) {
        for (const line of result.output.trimEnd().split("\n")) append("out", line);
      } else {
        append("info", "（勾上「用标程出答案」才会算 .out）");
      }
    } catch (e) {
      append("err", String(e));
    }
  }, [stem, settings, append]);

  const runStress = useCallback(
    async (options: StressOptions) => {
      if (!stem || stressBusy) return;
      setStressBusy(true);
      setStressResult(null);
      append("info", `开始对拍，最多 ${options.iterations} 组`);
      try {
        const result = await invoke<StressResult>("run_stress", { stem, settings, options });
        setStressResult(result);
        if (result.mismatch) {
          append("err", `第 ${result.mismatch.index} 组输出不一致（种子 ${result.mismatch.seed}）`);
        } else if (result.error) {
          append("err", result.error);
        } else if (result.cancelled) {
          append("info", `已停止（跑完 ${result.done} 组）`);
        } else {
          const skipped = result.skipped > 0 ? `，跳过 ${result.skipped} 组` : "";
          append("ok", `${result.done} 组全部一致${skipped}（${result.elapsedMs} ms）`);
        }
      } catch (e) {
        append("err", String(e));
        setStressResult({
          done: 0,
          mismatch: null,
          error: String(e),
          skipped: 0,
          cancelled: false,
          elapsedMs: 0,
        });
      } finally {
        setStressBusy(false);
      }
    },
    [stem, settings, stressBusy, append]
  );

  const cancelStress = useCallback(() => {
    void invoke("cancel_stress");
    append("info", "已请求停止，将在当前组结束后终止");
  }, [append]);

  const openFolder = useCallback(async () => {
    if (!stem) return;
    await invoke("open_problem_folder", { stem });
  }, [stem]);

  return {
    settings,
    setSettings,
    setCount,
    addRule,
    updateRule,
    removeRule,
    setSeedBase,
    setCode,
    setMode,
    setUseStd,
    exportToCode,
    addField,
    updateField,
    removeField,
    busy,
    progress,
    result,
    error,
    generate,
    preview,
    save,
    openFolder,
    logs,
    clearLogs,
    stressResult,
    stressBusy,
    runStress,
    cancelStress,
  };
}
