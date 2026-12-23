import { useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { invoke } from "@tauri-apps/api/core";
import AvatarCropper from "./AvatarCropper";
import { groupOf, tagChipStyle } from "../../config/algoTags";

/**
 * 「个人」页：左边是身份与各 OJ 数据，右边是算法/知识点回访列表。
 *
 * 现在只有界面和本地配置（handle、知识点都存 localStorage）；
 * 真正的 rating / 题目数拉取还没接——见 TODO 的「个人页数据接入」。
 */

export interface ProfileConfig {
  nickname: string;
  cfHandle: string;
  atcoderId: string;
}

/** 一条知识点：名字 + 标签 + 上次练的时间 */
export interface TopicEntry {
  id: string;
  name: string;
  tags: string[];
  /** 上次练的 Unix 毫秒；0 表示从没练过 */
  lastPracticedAt: number;
}

/** 超过这么多天没碰就标红 */
const STALE_DAYS = 20;

/** 单个站点的统计（跟 Rust 的 SiteStats 对齐） */
interface SiteStats {
  handle: string;
  rating: number | null;
  maxRating: number | null;
  solved: number | null;
  lastPracticeMs: number | null;
  error: string | null;
}

interface ProfileSnapshot {
  cf: SiteStats | null;
  atcoder: SiteStats | null;
  fetchedAtMs: number;
}

/** 后端存的个人数据（跟 Rust 的 UserProfile 对齐） */
interface UserProfileData {
  nickname: string;
  cfHandle: string;
  atcoderId: string;
  topics: TopicEntry[];
  snapshot: ProfileSnapshot | null;
}

const CARD: CSSProperties = {
  background: "var(--bg-elevated)",
  border: "1px solid var(--border)",
  borderRadius: 8,
  padding: "12px 14px",
  marginBottom: 12,
};

const INPUT: CSSProperties = {
  background: "rgba(255,255,255,0.08)",
  color: "#e6e6e6",
  border: "1px solid rgba(255,255,255,0.16)",
  borderRadius: 4,
  padding: "3px 6px",
  fontSize: 12,
  fontFamily: "inherit",
  outline: "none",
};

const SMALL: CSSProperties = { fontSize: 11, color: "var(--text-faint)" };

function daysSince(timestampMs: number): number | null {
  if (!timestampMs) return null;
  // 按「满 24 小时才算一天」计算：不足一天一律算今天，避免跨零点时歧义
  const elapsed = Date.now() - timestampMs;
  if (elapsed < 0) return 0; // 系统时钟比服务器慢时差值为负，按今天处理
  return Math.floor(elapsed / 86_400_000);
}

function daysText(days: number | null): string {
  if (days === null) return "从未";
  if (days === 0) return "今天";
  if (days === 1) return "昨天";
  return `${days} 天前`;
}

function daysColor(days: number | null, stale: boolean): string {
  if (days === null) return "var(--text-faint)";
  if (days > STALE_DAYS) return "#ff9b93";
  return stale ? "#5fd89a" : "var(--text-dim)";
}

export default function ProfilePage() {
  const [config, setConfig] = useState<ProfileConfig>({ nickname: "", cfHandle: "", atcoderId: "" });
  const [topics, setTopics] = useState<TopicEntry[]>([]);
  const [avatar, setAvatar] = useState<string | null>(null);
  const [cropSource, setCropSource] = useState<string | null>(null);
  const [loaded, setLoaded] = useState(false);
  const [snapshot, setSnapshot] = useState<ProfileSnapshot | null>(null);
  const [fetching, setFetching] = useState(false);
  const [fetchError, setFetchError] = useState("");
  const fileRef = useRef<HTMLInputElement | null>(null);
  const [newName, setNewName] = useState("");
  const [newTags, setNewTags] = useState("");
  const [filterTag, setFilterTag] = useState("");

  // 首次加载：从 user/profile.json + user/avatar.png 读
  useEffect(() => {
    let alive = true;
    (async () => {
      try {
        const data = await invoke<UserProfileData>("load_user_profile");
        if (!alive) return;
        setConfig({
          nickname: data.nickname ?? "",
          cfHandle: data.cfHandle ?? "",
          atcoderId: data.atcoderId ?? "",
        });
        setTopics(Array.isArray(data.topics) ? data.topics : []);
        if (data.snapshot) setSnapshot(data.snapshot);
      } catch {
        // 读不到就用默认值，不影响页面
      }
      try {
        const base64 = await invoke<string | null>("load_avatar");
        if (alive && base64) setAvatar(`data:image/png;base64,${base64}`);
      } catch {
        // 没有头像就不用管
      }
      if (alive) setLoaded(true);
    })();
    return () => {
      alive = false;
    };
  }, []);

  // 改动就落盘（防抖 400ms，避免每敲一个字写一次文件）
  useEffect(() => {
    if (!loaded) return;
    const timer = setTimeout(() => {
      void invoke("save_user_profile", {
        profile: { ...config, topics, snapshot },
      });
    }, 400);
    return () => clearTimeout(timer);
  }, [config, topics, snapshot, loaded]);

  // 可选的分组：知识点自带的标签 + 它所属的算法分组
  const allTags = useMemo(() => {
    const set = new Set<string>();
    topics.forEach((topic) => {
      topic.tags.forEach((tag) => set.add(tag));
      const group = groupOf(topic.name);
      if (group) set.add(group.group);
    });
    return Array.from(set).sort();
  }, [topics]);

  /** 最久没碰的在前；从没练过的算最久 */
  const sortedTopics = useMemo(() => {
    const filtered = filterTag
      ? topics.filter(
          (topic) => topic.tags.includes(filterTag) || groupOf(topic.name)?.group === filterTag
        )
      : topics;
    return [...filtered].sort((a, b) => {
      const da = a.lastPracticedAt || 0;
      const db = b.lastPracticedAt || 0;
      return da - db;
    });
  }, [topics, filterTag]);

  const staleCount = topics.filter((topic) => {
    const days = daysSince(topic.lastPracticedAt);
    return days === null || days > STALE_DAYS;
  }).length;

  const addTopic = () => {
    const name = newName.trim();
    if (!name) return;
    const tags = newTags
      .split(/[,，\s]+/)
      .map((tag) => tag.trim())
      .filter(Boolean);
    setTopics((prev) => [
      ...prev,
      { id: `${Date.now()}-${Math.random().toString(36).slice(2, 6)}`, name, tags, lastPracticedAt: 0 },
    ]);
    setNewName("");
    setNewTags("");
  };

  const markPracticed = (id: string) => {
    setTopics((prev) =>
      prev.map((topic) => (topic.id === id ? { ...topic, lastPracticedAt: Date.now() } : topic))
    );
  };

  const removeTopic = (id: string) => {
    setTopics((prev) => prev.filter((topic) => topic.id !== id));
  };

  const refresh = async () => {
    setFetching(true);
    setFetchError("");
    try {
      const data = await invoke<ProfileSnapshot>("fetch_user_stats", {
        cfHandle: config.cfHandle.trim(),
        atcoderId: config.atcoderId.trim(),
      });
      setSnapshot(data);
    } catch (e) {
      setFetchError(String(e));
    } finally {
      setFetching(false);
    }
  };

  return (
    <div style={{ maxWidth: 1100, margin: "0 auto", padding: "18px 24px 28px" }}>
      {/* 顶部标题 */}
      <div style={{ display: "flex", alignItems: "baseline", gap: 10, marginBottom: 14 }}>
        <span style={{ fontSize: 15, fontWeight: 600 }}>个人</span>
        <span style={{ ...SMALL, opacity: 0.8 }}>只读展示，不需要登录</span>
        {staleCount > 0 && (
          <span style={{ marginLeft: "auto", fontSize: 11, color: "#ff9b93" }}>
            {staleCount} 个知识点超过 {STALE_DAYS} 天没碰
          </span>
        )}
      </div>

      {cropSource && (
        <AvatarCropper
          source={cropSource}
          onCancel={() => setCropSource(null)}
          onDone={async (bytes) => {
            setCropSource(null);
            try {
              await invoke("save_avatar", { bytes: Array.from(bytes) });
              const base64 = await invoke<string | null>("load_avatar");
              if (base64) setAvatar(`data:image/png;base64,${base64}`);
            } catch (e) {
              alert(String(e));
            }
          }}
        />
      )}

      <div style={{ display: "flex", gap: 14, alignItems: "flex-start" }}>
        {/* ── 左栏：身份 + 各 OJ ── */}
        <div style={{ width: 380, flexShrink: 0 }}>
          {/* 身份卡 */}
          <div style={{ ...CARD, display: "flex", gap: 12, alignItems: "center" }}>
            <button
              className="avatar-btn"
              title="点击更换头像"
              onClick={() => fileRef.current?.click()}
              style={{
                width: 64,
                height: 64,
                borderRadius: "50%",
                border: "1px solid rgba(255,255,255,0.18)",
                padding: 0,
                overflow: "hidden",
                flexShrink: 0,
                cursor: "pointer",
                background: avatar
                  ? `center/cover no-repeat url(${avatar})`
                  : "linear-gradient(135deg, rgba(110,168,254,0.45), rgba(240,113,120,0.45))",
                color: "#fff",
                fontSize: 22,
                fontWeight: 700,
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
              }}
            >
              {avatar ? "" : (config.nickname || config.cfHandle || "?").slice(0, 1).toUpperCase()}
            </button>

            <input
              ref={fileRef}
              type="file"
              accept="image/*"
              style={{ display: "none" }}
              onChange={(e) => {
                const file = e.target.files?.[0];
                e.target.value = "";
                if (!file) return;
                const reader = new FileReader();
                reader.onload = () => setCropSource(String(reader.result));
                reader.readAsDataURL(file);
              }}
            />
            <div style={{ flex: 1, minWidth: 0 }}>
              <input
                style={{ ...INPUT, width: "100%", fontSize: 14, fontWeight: 600 }}
                value={config.nickname}
                placeholder="昵称"
                onChange={(e) => setConfig((prev) => ({ ...prev, nickname: e.target.value }))}
              />
              <div style={{ ...SMALL, marginTop: 4 }}>
                {topics.length} 个知识点 · 其中 {staleCount} 个待回访
              </div>
            </div>
          </div>

          {/* Codeforces */}
          <div style={CARD}>
            <div style={{ display: "flex", alignItems: "center", marginBottom: 8 }}>
              <span style={{ fontSize: 13, fontWeight: 600, color: "#f07178" }}>Codeforces</span>
              <input
                style={{ ...INPUT, marginLeft: "auto", width: 150 }}
                value={config.cfHandle}
                placeholder="handle"
                onChange={(e) => setConfig((prev) => ({ ...prev, cfHandle: e.target.value }))}
              />
            </div>
            <StatRow pairs={statsPairs(snapshot?.cf ?? null)} />
            {snapshot?.cf?.error && <div style={{ ...SMALL, color: "#ff9b93", marginTop: 6 }}>{snapshot.cf.error}</div>}
          </div>

          {/* AtCoder */}
          <div style={CARD}>
            <div style={{ display: "flex", alignItems: "center", marginBottom: 8 }}>
              <span style={{ fontSize: 13, fontWeight: 600, color: "#c3e88d" }}>AtCoder</span>
              <input
                style={{ ...INPUT, marginLeft: "auto", width: 150 }}
                value={config.atcoderId}
                placeholder="ID"
                onChange={(e) => setConfig((prev) => ({ ...prev, atcoderId: e.target.value }))}
              />
            </div>
            <StatRow pairs={statsPairs(snapshot?.atcoder ?? null)} />
            {snapshot?.atcoder?.error && (
              <div style={{ ...SMALL, color: "#ff9b93", marginTop: 6 }}>{snapshot.atcoder.error}</div>
            )}
          </div>

          <div style={{ display: "flex", alignItems: "center", gap: 10 }}>
            <button
              className="ghost-btn"
              style={{ color: "var(--accent-blue)", borderColor: "rgba(110,168,254,0.4)", fontWeight: 600 }}
              disabled={fetching}
              onClick={() => void refresh()}
            >
              {fetching ? "拉取中…" : "刷新数据"}
            </button>
            <span style={{ ...SMALL, flex: 1, minWidth: 0, wordBreak: "break-all" }}>
              {fetchError || (snapshot ? `上次拉取：${formatWhen(snapshot.fetchedAtMs)}` : "还没有拉取过")}
            </span>
          </div>
        </div>

        {/* ── 右栏：知识点回访 ── */}
        <div style={{ flex: 1, minWidth: 0 }}>
          <div style={CARD}>
            <div style={{ display: "flex", alignItems: "center", marginBottom: 10 }}>
              <span style={{ fontSize: 13, fontWeight: 600 }}>知识点回访</span>
              <span style={{ ...SMALL, marginLeft: 8 }}>
                超过 {STALE_DAYS} 天没碰的标红
              </span>
              <select
                className="form-select"
                value={filterTag}
                onChange={(e) => setFilterTag(e.target.value)}
                style={{ marginLeft: "auto", width: 110 }}
              >
                <option value="">全部分组</option>
                {allTags.map((tag) => (
                  <option key={tag} value={tag}>
                    {tag}
                  </option>
                ))}
              </select>
            </div>

            {/* 新增一条 */}
            <div style={{ display: "flex", gap: 6, marginBottom: 10, flexWrap: "wrap" }}>
              <input
                style={{ ...INPUT, flex: 1, minWidth: 120 }}
                value={newName}
                placeholder="知识点，例如 线段树 lazy"
                onChange={(e) => setNewName(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") addTopic();
                }}
              />
              <input
                style={{ ...INPUT, width: 160 }}
                value={newTags}
                placeholder="标签，空格分隔"
                onChange={(e) => setNewTags(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") addTopic();
                }}
              />
              <button className="ghost-btn" onClick={addTopic} disabled={!newName.trim()}>
                添加
              </button>
            </div>

            {/* 列表 */}
            {sortedTopics.length === 0 ? (
              <div style={{ ...SMALL, padding: "18px 0", textAlign: "center" }}>
                还没有记录。想到一个该回访的知识点，就加进来。
              </div>
            ) : (
              <div>
                {sortedTopics.map((topic) => {
                  const days = daysSince(topic.lastPracticedAt);
                  const stale = days === null || days > STALE_DAYS;
                  return (
                    <div
                      key={topic.id}
                      style={{
                        display: "flex",
                        alignItems: "center",
                        gap: 8,
                        padding: "6px 8px",
                        borderRadius: 6,
                        marginBottom: 4,
                        background: stale ? "rgba(255,155,147,0.08)" : "rgba(255,255,255,0.03)",
                        border: `1px solid ${stale ? "rgba(255,155,147,0.28)" : "transparent"}`,
                      }}
                    >
                      <span style={{ fontSize: 12, color: "var(--text)" }}>{topic.name}</span>
                      {chipsOf(topic).map((chip) => (
                        <span key={chip} style={tagChipStyle(chip)}>
                          {chip}
                        </span>
                      ))}
                      <span
                        style={{
                          marginLeft: "auto",
                          fontSize: 11,
                          color: daysColor(days, true),
                          fontWeight: stale ? 600 : 400,
                        }}
                      >
                        {daysText(days)}
                      </span>
                      <button
                        className="ghost-btn"
                        style={{ padding: "1px 8px", fontSize: 11 }}
                        title="记录今天练过"
                        onClick={() => markPracticed(topic.id)}
                      >
                        记一次
                      </button>
                      <button
                        className="ghost-btn"
                        style={{ padding: "1px 6px", fontSize: 11, color: "#ff9b93" }}
                        title="删除"
                        onClick={() => removeTopic(topic.id)}
                      >
                        ✕
                      </button>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}

/** 一条知识点要显示的标签：优先自己的标签，否则用它所属的算法分组 */
function chipsOf(topic: { name: string; tags: string[] }): string[] {
  if (topic.tags.length > 0) return topic.tags;
  const group = groupOf(topic.name);
  return group ? [group.group] : [];
}

/** 把快照变成四栏统计 */
function statsPairs(stats: SiteStats | null): [string, string][] {
  if (!stats) {
    return [["rating", "—"], ["最高", "—"], ["已解决", "— 题"], ["上次练习", "—"]];
  }
  return [
    ["rating", stats.rating !== null ? String(stats.rating) : "—"],
    ["最高", stats.maxRating !== null ? String(stats.maxRating) : "—"],
    ["已解决", stats.solved !== null ? `${stats.solved} 题` : "—"],
    ["上次练习", stats.lastPracticeMs ? daysText(daysSince(stats.lastPracticeMs)) : "—"],
  ];
}

/** 相对时间：刚刚 / N 分钟前 / N 小时前 / N 天前 */
function formatWhen(timestampMs: number): string {
  if (!timestampMs) return "未知";
  const diff = Date.now() - timestampMs;
  const minutes = Math.floor(diff / 60_000);
  if (minutes < 1) return "刚刚";
  if (minutes < 60) return `${minutes} 分钟前`;
  const hours = Math.floor(minutes / 60);
  if (hours < 24) return `${hours} 小时前`;
  return `${Math.floor(hours / 24)} 天前`;
}

/** 一行四个统计：标签 + 值 */
function StatRow({ pairs }: { pairs: [string, string][] }) {
  return (
    <div style={{ display: "flex", gap: 16, flexWrap: "wrap", fontSize: 12 }}>
      {pairs.map(([label, value]) => (
        <span key={label} style={{ color: "var(--text-dim)" }}>
          {label} <b style={{ color: "var(--text)" }}>{value}</b>
        </span>
      ))}
    </div>
  );
}
