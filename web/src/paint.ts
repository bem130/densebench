/** 末尾の null は矩形、文字列は単一行テキストを表す。色は 0xRRGGBB。 */
export type Primitive = readonly [
  x: number, y: number, width: number, height: number, rgb: number, text: string | null
];

/** 全体の縦横比を維持し、Canvas の描画領域に収まる最大の倍率で表示する。 */
export function paint(
  ctx: CanvasRenderingContext2D,
  [width, height]: readonly [number, number],
  commands: Iterable<Primitive>,
  font = 'Consolas, monospace',
): void {
  const { width: w, height: h } = ctx.canvas;
  const scale = Math.min(w / width, h / height);
  if (!(width > 0 && height > 0 && scale > 0 && Number.isFinite(scale))) return;
  ctx.save();
  try {
    ctx.setTransform(scale, 0, 0, scale, (w - width * scale) / 2, (h - height * scale) / 2);
    ctx.textAlign = 'left';
    ctx.textBaseline = 'middle';
    for (const [x, y, dx, dy, rgb, text] of commands) {
      if (dx <= 0 || dy <= 0) continue;
      ctx.fillStyle = '#' + (rgb & 0xffffff).toString(16).padStart(6, '0');
      if (text === null) {
        ctx.fillRect(x, y, dx, dy);
      } else {
        const clip = new Path2D();
        clip.rect(x, y, dx, dy);
        ctx.save();
        ctx.clip(clip);
        ctx.font = dy * 1.08 + 'px ' + font;
        ctx.fillText(text, x, y + dy / 2);
        ctx.restore();
      }
    }
  } finally {
    ctx.restore();
  }
}
