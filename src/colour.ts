/** Hue in degrees, then saturation and brightness from 0 to 1. */
export type Hsv = [number, number, number];

export function toHsv(hex: string): Hsv {
  const [r, g, b] = [1, 3, 5].map((at) => Number.parseInt(hex.slice(at, at + 2), 16) / 255);
  const most = Math.max(r, g, b);
  const range = most - Math.min(r, g, b);
  let sixth = 0;
  if (range) {
    if (most === r) sixth = (g - b) / range;
    else if (most === g) sixth = (b - r) / range + 2;
    else sixth = (r - g) / range + 4;
  }
  return [(sixth * 60 + 360) % 360, most && range / most, most];
}

export function fromHsv([hue, saturation, value]: Hsv): string {
  const channel = (at: number) => {
    const k = (at + hue / 60) % 6;
    const part = value - value * saturation * Math.max(0, Math.min(k, 4 - k, 1));
    return Math.round(part * 255).toString(16).padStart(2, "0");
  };
  return `#${channel(5)}${channel(3)}${channel(1)}`;
}
