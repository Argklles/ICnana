import { useEffect, useRef, useState } from "react";

/**
 * 头像裁剪：选一张图 → 拖动/缩放 → 裁成正方形 → 输出 256×256 PNG 字节。
 *
 * 只在本地做，不传任何地方。
 */
export default function AvatarCropper({
  source,
  onCancel,
  onDone,
}: {
  /** 用户选的图片（data URL） */
  source: string;
  onCancel: () => void;
  /** 裁好的 PNG 字节 */
  onDone: (bytes: Uint8Array) => void | Promise<void>;
}) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const imageRef = useRef<HTMLImageElement | null>(null);
  const dragRef = useRef<{ startX: number; startY: number; offsetX: number; offsetY: number } | null>(null);

  /** 铺满预览框所需的缩放（1.0× = 刚好铺满） */
  const [baseScale, setBaseScale] = useState(1);
  const [scale, setScale] = useState(1);
  const [offset, setOffset] = useState({ x: 0, y: 0 });
  const [ready, setReady] = useState(false);

  const VIEW = 320; // 预览框边长
  const OUTPUT = 256; // 输出分辨率

  // 加载图片：初始缩放到「短边铺满预览框」
  useEffect(() => {
    const image = new Image();
    image.onload = () => {
      imageRef.current = image;
      const base = Math.max(VIEW / image.width, VIEW / image.height);
      setBaseScale(base);
      setScale(base);
      setOffset({ x: 0, y: 0 });
      setReady(true);
    };
    image.src = source;
  }, [source]);

  // 预览：把图片按 scale/offset 画进方块
  useEffect(() => {
    const canvas = canvasRef.current;
    const image = imageRef.current;
    if (!canvas || !image || !ready) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    ctx.clearRect(0, 0, VIEW, VIEW);
    ctx.fillStyle = "rgba(0,0,0,0.35)";
    ctx.fillRect(0, 0, VIEW, VIEW);

    const drawW = image.width * scale;
    const drawH = image.height * scale;
    const x = (VIEW - drawW) / 2 + offset.x;
    const y = (VIEW - drawH) / 2 + offset.y;
    ctx.drawImage(image, x, y, drawW, drawH);
  }, [scale, offset, ready]);

  const toOutput = async () => {
    const image = imageRef.current;
    if (!image) return;
    const canvas = document.createElement("canvas");
    canvas.width = OUTPUT;
    canvas.height = OUTPUT;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const ratio = OUTPUT / VIEW;
    const drawW = image.width * scale * ratio;
    const drawH = image.height * scale * ratio;
    const x = (OUTPUT - drawW) / 2 + offset.x * ratio;
    const y = (OUTPUT - drawH) / 2 + offset.y * ratio;
    ctx.drawImage(image, x, y, drawW, drawH);

    const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, "image/png"));
    if (!blob) return;
    const buffer = await blob.arrayBuffer();
    await onDone(new Uint8Array(buffer));
  };

  const startDrag = (event: React.MouseEvent) => {
    dragRef.current = { startX: event.clientX, startY: event.clientY, offsetX: offset.x, offsetY: offset.y };
    const move = (e: MouseEvent) => {
      const drag = dragRef.current;
      if (!drag) return;
      setOffset({ x: drag.offsetX + (e.clientX - drag.startX), y: drag.offsetY + (e.clientY - drag.startY) });
    };
    const up = () => {
      dragRef.current = null;
      window.removeEventListener("mousemove", move);
      window.removeEventListener("mouseup", up);
    };
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", up);
  };

  return (
    <div
      style={{
        position: "fixed",
        inset: 0,
        background: "rgba(0,0,0,0.55)",
        display: "flex",
        alignItems: "center",
        justifyContent: "center",
        zIndex: 10000,
      }}
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onCancel();
      }}
    >
      <div
        style={{
          background: "rgba(18,18,26,0.98)",
          border: "1px solid rgba(255,255,255,0.14)",
          borderRadius: 12,
          padding: 18,
          color: "#fff",
          width: 380,
        }}
      >
        <div style={{ fontSize: 14, fontWeight: 600, marginBottom: 4 }}>裁剪头像</div>
        <div style={{ fontSize: 11, color: "rgba(255,255,255,0.5)", marginBottom: 12 }}>
          拖动图片调整位置，滚轮或滑块缩放；只保存中间方形区域。
        </div>

        <div
          onMouseDown={startDrag}
          onWheel={(e) => {
            e.preventDefault();
            setScale((prev) => {
              const next = prev - e.deltaY * 0.002 * baseScale;
              return Math.max(baseScale * 0.5, Math.min(baseScale * 3, next));
            });
          }}
          style={{
            width: VIEW,
            height: VIEW,
            margin: "0 auto 12px",
            borderRadius: 8,
            overflow: "hidden",
            cursor: "grab",
            position: "relative",
            border: "1px solid rgba(255,255,255,0.12)",
          }}
        >
          <canvas ref={canvasRef} width={VIEW} height={VIEW} style={{ display: "block" }} />
          {/* 圆形遮罩：提示最终显示是圆的 */}
          <div
            style={{
              position: "absolute",
              inset: 0,
              pointerEvents: "none",
              boxShadow: "0 0 0 9999px rgba(0,0,0,0.35) inset",
              borderRadius: 8,
            }}
          />
        </div>

        <div style={{ display: "flex", alignItems: "center", gap: 8, marginBottom: 14 }}>
          <span style={{ fontSize: 11, color: "rgba(255,255,255,0.5)" }}>缩放</span>
          <input
            type="range"
            className="range"
            min={0.5}
            max={3}
            step={0.01}
            value={baseScale > 0 ? scale / baseScale : 1}
            onChange={(e) => setScale(baseScale * Number(e.target.value))}
            style={{ flex: 1 }}
          />
          <span
            style={{
              fontSize: 11,
              color: "rgba(255,255,255,0.45)",
              width: 42,
              textAlign: "right",
              fontVariantNumeric: "tabular-nums",
            }}
          >
            {(baseScale > 0 ? scale / baseScale : 1).toFixed(2)}×
          </span>
        </div>

        <div style={{ display: "flex", gap: 8, justifyContent: "flex-end" }}>
          <button className="ghost-btn" onClick={onCancel}>
            取消
          </button>
          <button
            className="ghost-btn"
            style={{ background: "var(--accent-blue)", color: "#fff", border: "none", fontWeight: 600 }}
            disabled={!ready}
            onClick={() => void toOutput()}
          >
            使用这张
          </button>
        </div>
      </div>
    </div>
  );
}
