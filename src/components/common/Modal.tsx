import { CSSProperties, ReactNode, useEffect } from "react";

/** 通用弹窗外壳：遮罩 + 居中面板，跟「接收新题目」那个保持一样的观感 */
export function Modal({
  title,
  children,
  onClose,
  width = 560,
  scroll = true,
  panelBackground = "rgba(18, 18, 26, 0.97)",
  footer,
}: {
  title: string;
  children: ReactNode;
  onClose: () => void;
  width?: number;
  /** false = 内容区不滚动，交给子元素自己分栏滚 */
  scroll?: boolean;
  /** 面板底色：深色叠深色会看不清，需要的调用方可以换成不透明色 */
  panelBackground?: string;
  /** 页脚按钮：不传 = 默认「知道了」；传 null = 不渲染页脚（调用方自己有按钮） */
  footer?: ReactNode | null;
}) {
  // Esc 关闭：万一哪个弹窗卡住，至少有个退路
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  const btn: CSSProperties = {
    borderRadius: 6,
    cursor: "pointer",
    padding: "7px 16px",
    fontSize: 13,
    background: "var(--accent-blue)",
    color: "#fff",
    border: "none",
    fontWeight: 600,
  };

  return (
    <div
      className="modal-overlay"
      onMouseDown={(e) => {
        // 点遮罩关闭，点面板本身不关
        if (e.target === e.currentTarget) onClose();
      }}
      style={{
        position: "fixed",
        inset: 0,
        background: "rgba(0,0,0,0.45)",
        display: "flex",
        justifyContent: "center",
        alignItems: "center",
        zIndex: 9999,
        pointerEvents: "auto",
      }}
    >
      <div
        className="modal-panel"
        style={{
          background: panelBackground,
          border: "1px solid rgba(255,255,255,0.14)",
          borderRadius: 12,
          width,
          maxHeight: "80vh",
          display: "flex",
          flexDirection: "column",
          color: "#fff",
          boxShadow: "0 18px 48px rgba(0,0,0,0.5)",
        }}
      >
        <div
          style={{
            display: "flex",
            alignItems: "center",
            padding: "14px 18px",
            borderBottom: "1px solid rgba(255,255,255,0.10)",
            flexShrink: 0,
          }}
        >
          <h3 style={{ margin: 0, fontSize: 15, fontWeight: 600 }}>{title}</h3>
          <button
            onClick={onClose}
            title="关闭"
            style={{ marginLeft: "auto", background: "transparent", border: "none", color: "rgba(255,255,255,0.5)", fontSize: 16, cursor: "pointer" }}
          >
            ✕
          </button>
        </div>

        <div
          style={{
            padding: "14px 18px",
            overflowY: scroll ? "auto" : "hidden",
            minHeight: 0,
            flex: 1,
            display: "flex",
            flexDirection: "column",
            fontSize: 13,
            lineHeight: 1.75,
            color: "rgba(255,255,255,0.82)",
          }}
        >
          {children}
        </div>

        {footer !== null && (
        <div style={{ display: "flex", justifyContent: "flex-end", padding: "12px 18px", flexShrink: 0 }}>
          {footer ?? (
            <button style={btn} onClick={onClose}>
              知道了
            </button>
          )}
        </div>
        )}
      </div>
    </div>
  );
}
