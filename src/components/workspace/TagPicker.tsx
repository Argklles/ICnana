import { useEffect, useMemo, useRef, useState } from "react";

import { TAG_GROUPS, tagSlot } from "../../config/algoTags";
import { Modal } from "../common/Modal";

/**
 * 记录本题：手动勾选这道题用到的算法。
 *
 * 选中即生效（防抖写盘），没有「保存」这一步——关掉就是完成。
 */
export default function TagPicker({
  selected,
  onChange,
  onClose,
}: {
  selected: string[];
  /** 勾选变化时立刻回调（调用方负责落盘） */
  onChange: (tags: string[]) => void | Promise<void>;
  onClose: () => void;
}) {
  const [picked, setPicked] = useState<string[]>(selected);
  const [filter, setFilter] = useState("");
  const [custom, setCustom] = useState("");
  const latestRef = useRef<string[]>(selected);
  const savedRef = useRef<string[]>(selected);

  /** 点选只改本地状态：关窗时才写盘，避免点一下就往知识点里塞一条 */
  const commit = (next: string[]) => {
    setPicked(next);
    latestRef.current = next;
  };

  /** 关闭：有变化才提交一次 */
  const finish = () => {
    const changed =
      latestRef.current.length !== savedRef.current.length ||
      latestRef.current.some((tag, index) => tag !== savedRef.current[index]);
    if (changed) void onChange(latestRef.current);
    onClose();
  };

  // 直接点遮罩 / Esc 关掉时也要提交
  useEffect(
    () => () => {
      const changed =
        latestRef.current.length !== savedRef.current.length ||
        latestRef.current.some((tag, index) => tag !== savedRef.current[index]);
      if (changed) void onChange(latestRef.current);
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    []
  );

  const toggle = (tag: string) => {
    commit(picked.includes(tag) ? picked.filter((item) => item !== tag) : [...picked, tag]);
  };

  const groups = useMemo(() => {
    const keyword = filter.trim().toLowerCase();
    if (!keyword) return TAG_GROUPS;
    return TAG_GROUPS.map((group) => ({
      ...group,
      tags: group.tags.filter((tag) => tag.toLowerCase().includes(keyword)),
    })).filter((group) => group.tags.length > 0);
  }, [filter]);

  const addCustom = () => {
    const tag = custom.trim();
    if (!tag || picked.includes(tag)) return;
    commit([...picked, tag]);
    setCustom("");
  };

  const customTags = picked.filter((tag) => !TAG_GROUPS.some((group) => group.tags.includes(tag)));

  return (
    <Modal
      title="记录本题"
      onClose={finish}
      width={660}
      panelBackground="#22242e"
      scroll={false}
      footer={null}
    >
      <div style={{ display: "flex", gap: 8, marginBottom: 12 }}>
        <input
          className="form-input"
          style={{ flex: 1, height: 26 }}
          value={filter}
          placeholder="搜索算法"
          onChange={(e) => setFilter(e.target.value)}
        />
        <input
          className="form-input"
          style={{ width: 170, height: 26 }}
          value={custom}
          placeholder="自定义，回车添加"
          onChange={(e) => setCustom(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") addCustom();
          }}
        />
        <button className="ghost-btn" onClick={addCustom} disabled={!custom.trim()}>
          添加
        </button>
      </div>

      <div style={{ maxHeight: 380, overflowY: "auto", paddingRight: 4 }}>
        {groups.map((group) => (
          <div key={group.group} style={{ marginBottom: 14 }}>
            <div
              style={{
                display: "flex",
                alignItems: "center",
                gap: 8,
                marginBottom: 8,
                color: `var(--tag-${group.slot})`,
                fontSize: 11,
                fontWeight: 700,
              }}
            >
              <span>{group.group}</span>
              <span style={{ flex: 1, height: 1, background: "rgba(255,255,255,0.08)" }} />
            </div>
            <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
              {group.tags.map((tag) => {
                const active = picked.includes(tag);
                const slot = tagSlot(tag);
                return (
                  <button
                    key={tag}
                    onClick={() => toggle(tag)}
                    style={{
                      height: 26,
                      padding: "0 10px",
                      borderRadius: 6,
                      fontSize: 12,
                      cursor: "pointer",
                      fontWeight: active ? 700 : 400,
                      color: active ? "#fff" : "rgba(255,255,255,0.82)",
                      background: active ? `var(--tag-${slot}-strong)` : "rgba(255,255,255,0.07)",
                      border: `1px solid ${active ? `var(--tag-${slot})` : "rgba(255,255,255,0.16)"}`,
                      transition: "background 0.12s, border-color 0.12s",
                    }}
                  >
                    {tag}
                  </button>
                );
              })}
            </div>
          </div>
        ))}

        {customTags.length > 0 && (
          <div style={{ marginBottom: 8 }}>
            <div
              style={{
                display: "flex",
                alignItems: "center",
                gap: 8,
                marginBottom: 8,
                color: "#8b949e",
                fontSize: 11,
                fontWeight: 700,
              }}
            >
              <span>自定义</span>
              <span style={{ flex: 1, height: 1, background: "rgba(255,255,255,0.08)" }} />
            </div>
            <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
              {customTags.map((tag) => (
                <button
                  key={tag}
                  onClick={() => toggle(tag)}
                  style={{
                    height: 26,
                    padding: "0 10px",
                    borderRadius: 6,
                    fontSize: 12,
                    cursor: "pointer",
                    color: "#fff",
                    background: "rgba(255,255,255,0.14)",
                    border: "1px solid rgba(255,255,255,0.22)",
                  }}
                >
                  {tag} ✕
                </button>
              ))}
            </div>
          </div>
        )}
      </div>

      <div
        style={{
          display: "flex",
          alignItems: "center",
          gap: 10,
          marginTop: 12,
          paddingTop: 12,
          borderTop: "1px solid rgba(255,255,255,0.12)",
        }}
      >
        <span style={{ fontSize: 11, color: "rgba(255,255,255,0.55)" }}>
          已选 {picked.length} 个算法 · 点「完成」保存
        </span>
        <button
          className="ghost-btn"
          style={{
            marginLeft: "auto",
            background: "var(--accent-blue)",
            color: "#fff",
            border: "none",
            fontWeight: 600,
          }}
          onClick={finish}
        >
          完成
        </button>
      </div>
    </Modal>
  );
}
