/**
 * 颜色小工具：从主题的强调色生成一组派生色。
 *
 * 标签分组不再写死 7 个色值，而是以用户的强调色为基准做色相偏移——
 * 换主题时标签跟着变，组与组之间仍然能一眼区分。
 */

type Rgb = { r: number; g: number; b: number };

/** 解析 #rgb / #rrggbb / rgb() / rgba() */
export function parseColor(text: string): Rgb | null {
  const value = text.trim();

  const hex = value.match(/^#([0-9a-f]{3}|[0-9a-f]{6})$/i);
  if (hex) {
    const raw = hex[1];
    if (raw.length === 3) {
      return {
        r: parseInt(raw[0] + raw[0], 16),
        g: parseInt(raw[1] + raw[1], 16),
        b: parseInt(raw[2] + raw[2], 16),
      };
    }
    return {
      r: parseInt(raw.slice(0, 2), 16),
      g: parseInt(raw.slice(2, 4), 16),
      b: parseInt(raw.slice(4, 6), 16),
    };
  }

  const rgb = value.match(/^rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)/i);
  if (rgb) {
    return { r: Number(rgb[1]), g: Number(rgb[2]), b: Number(rgb[3]) };
  }

  return null;
}

function toHsl({ r, g, b }: Rgb): { h: number; s: number; l: number } {
  const rn = r / 255;
  const gn = g / 255;
  const bn = b / 255;
  const max = Math.max(rn, gn, bn);
  const min = Math.min(rn, gn, bn);
  const l = (max + min) / 2;

  if (max === min) return { h: 0, s: 0, l };

  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);

  let h: number;
  if (max === rn) h = ((gn - bn) / d + (gn < bn ? 6 : 0)) / 6;
  else if (max === gn) h = ((bn - rn) / d + 2) / 6;
  else h = ((rn - gn) / d + 4) / 6;

  return { h: h * 360, s, l };
}

function fromHsl(h: number, s: number, l: number): Rgb {
  const hue = ((h % 360) + 360) % 360 / 360;
  if (s === 0) {
    const v = Math.round(l * 255);
    return { r: v, g: v, b: v };
  }
  const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
  const p = 2 * l - q;
  const channel = (t: number) => {
    let temp = t;
    if (temp < 0) temp += 1;
    if (temp > 1) temp -= 1;
    if (temp < 1 / 6) return p + (q - p) * 6 * temp;
    if (temp < 1 / 2) return q;
    if (temp < 2 / 3) return p + (q - p) * (2 / 3 - temp) * 6;
    return p;
  };
  return {
    r: Math.round(channel(hue + 1 / 3) * 255),
    g: Math.round(channel(hue) * 255),
    b: Math.round(channel(hue - 1 / 3) * 255),
  };
}

export function toHex({ r, g, b }: Rgb): string {
  const part = (v: number) => Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, "0");
  return `#${part(r)}${part(g)}${part(b)}`;
}

export function withAlpha({ r, g, b }: Rgb, alpha: number): string {
  return `rgba(${Math.round(r)}, ${Math.round(g)}, ${Math.round(b)}, ${alpha})`;
}

/** 与白色混合（t = 0 原色，1 纯白） */
export function lighten(color: Rgb, t: number): Rgb {
  return {
    r: color.r + (255 - color.r) * t,
    g: color.g + (255 - color.g) * t,
    b: color.b + (255 - color.b) * t,
  };
}

export interface TagPaletteEntry {
  /** 文字色（hex） */
  solid: string;
  /** 背景（半透明 rgba） */
  bg: string;
  /** 边框（半透明 rgba） */
  border: string;
  /** 选中时的更重背景 */
  strong: string;
}

/**
 * 以强调色为基准，按色相偏移生成一组派生色。
 *
 * @param base   强调色（用户的 --accent-blue）
 * @param count  要几组
 * @param step   色相步长（42° 时 7 组基本不撞色）
 */
export function buildTagPalette(base: string, count = 10): TagPaletteEntry[] {
  const step = 360 / Math.max(1, count);
  const parsed = parseColor(base) ?? { r: 110, g: 168, b: 254 };
  const hsl = toHsl(parsed);

  // 强调色往往偏亮、偏淡，标签需要稍微饱和一点才在玻璃上看得清
  const saturation = Math.min(0.9, Math.max(0.45, hsl.s));
  const lightness = Math.min(0.78, Math.max(0.62, hsl.l + 0.06));

  const palette: TagPaletteEntry[] = [];
  for (let index = 0; index < count; index += 1) {
    const rgb = fromHsl(hsl.h + index * step, saturation, lightness);
    const soft = lighten(rgb, 0.08);
    palette.push({
      solid: toHex(rgb),
      bg: withAlpha(soft, 0.26),
      border: withAlpha(rgb, 0.55),
      strong: withAlpha(rgb, 0.62),
    });
  }
  return palette;
}

/** 把调色板写进 CSS 变量，供 tagChipStyle 用 */
export function applyTagPalette(style: CSSStyleDeclaration, base: string, count = 10) {
  const palette = buildTagPalette(base, count);
  palette.forEach((entry, index) => {
    style.setProperty(`--tag-${index + 1}`, entry.solid);
    style.setProperty(`--tag-${index + 1}-bg`, entry.bg);
    style.setProperty(`--tag-${index + 1}-bd`, entry.border);
    style.setProperty(`--tag-${index + 1}-strong`, entry.strong);
  });
}
