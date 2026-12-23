import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
// 记得引入你之前定义的类型
import { TestCase, WorkspaceFile } from "../config/types";
import { useTauriEvent } from "./useTauriEvent";

// 🎯 核心概念：因为你的 handleMergeToCurrent 需要用到 activeFile 等数据
// 这些数据属于 useWorkspace，所以我们需要通过参数把它们传进这个 Hook 里
interface UseProblemProps {
  activeFile: string;
  switchFile: (file: string) => Promise<void>;
  setTestCases: React.Dispatch<React.SetStateAction<TestCase[]>>;
  setFiles: React.Dispatch<React.SetStateAction<WorkspaceFile[]>>;
  /** 拉取题目后刷新集合（新 OJ 分组是后端刚建出来的） */
  refreshCollections: () => Promise<void>;
}

export function useProblem({ activeFile, switchFile, setTestCases, setFiles, refreshCollections }: UseProblemProps) {
  // 1️⃣ 待处理的新题目队列：连续拉取时排队，不互相覆盖
  const [pendingProblems, setPendingProblems] = useState<string[]>([]);
  const incomingProblem = pendingProblems[0] ?? null;
  const shiftQueue = () => setPendingProblems((q) => q.slice(1));

  // 2️⃣ 监听「有新题目」事件
  useTauriEvent<string>("oj_problem_received", (stem) => {
    console.debug("[cc] 收到新题目:", stem);
    setPendingProblems((q) => (q.includes(stem) ? q : [...q, stem]));
  });

  // 3️⃣ 你的处理函数们
  const handleOpenNewPage = async (stem: string) => {
    shiftQueue();
    const updatedFiles = await invoke<WorkspaceFile[]>("list_workspace_files");
    setFiles(updatedFiles);
    // 后端在拉取落盘时已经把这道题归进对应 OJ 的收藏夹，这里同步一次界面
    await refreshCollections();
    await switchFile(stem);
  };

  const handleMergeToCurrent = async (stem: string) => {
    shiftQueue();

    // 这里直接使用参数传进来的 activeFile
    if (!activeFile) {
      alert("当前没有选中的代码页，无法导入喵！");
      return;
    }

    if (stem === activeFile) {
      alert("笨蛋，新发来的题目和当前题目是同一个啦，不需要导入喵！");
      return;
    }

    try {
      await invoke("load_workspace_file", { filename: activeFile });
      console.debug(`[cc] 合并 ${stem} 到 ${activeFile}`);

      const newCases = await invoke<TestCase[]>("load_test_cases", { filename: stem });
      setTestCases(newCases);
      
      await invoke("save_test_cases", { 
        filename: activeFile, 
        cases: newCases 
      });

      await invoke("delete_workspace_file", { filename: stem });
      console.debug("[cc] 合并完成");
    } catch (e) {
      console.error("合并样例失败了喵:", e);
      const updatedFiles = await invoke<WorkspaceFile[]>("list_workspace_files");
      setFiles(updatedFiles);
      await refreshCollections();
      alert("目标文件可能已经被删除了喵，列表已为你刷新！报错：" + e); 
    }
  };

  const handleIgnore = async (stem: string) => {
    shiftQueue();
    await invoke("delete_workspace_file", { filename: stem });
    // 删除会顺手清掉集合里的引用，界面跟着刷新
    await refreshCollections();
  };

  // 4️⃣ 最后，把 UI 组件需要用到的状态和方法 return 出去
  return {
    incomingProblem,
    handleOpenNewPage,
    handleMergeToCurrent,
    handleIgnore
  };
}