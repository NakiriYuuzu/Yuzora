// One slot per actual poll, including missed samples. Growing a bar borrows
// space separately from each side, so the selected time stays under the cursor.
export const COUNT = 30;

export function points(history = [], count = COUNT) {
  const items = history.slice(-count);
  return [...Array(count - items.length).fill(null), ...items];
}

export function slotAt(x, width) {
  return Math.max(0, Math.min(COUNT - 1, Math.floor(x / width * COUNT)));
}

export function segments(samples, key, width, active, gap = 2) {
  const cell = (width - gap * (samples.length - 1)) / samples.length;
  const peak = Math.max(1, ...samples.map((p) => p?.usage?.[key] ?? 0));
  const weights = samples.map((_, i) => active < 0 ? 1 : 1 + 1.5 * Math.exp(-0.5 * ((i - active) / 2.4) ** 2));
  const sum = (list) => list.reduce((a, b) => a + b, 0);
  const extra = (n) => Math.min(2, n * 0.45) * cell;
  const scale = (side) => (side.length * cell - extra(side.length)) / (sum(side) || 1);
  const left = active < 0 ? cell : scale(weights.slice(0, active));
  const right = active < 0 ? cell : scale(weights.slice(active + 1));
  return samples.map((p, i) => ({
    point: p,
    width: i === active ? cell + extra(i) + extra(samples.length - i - 1) : weights[i] * (i < active ? left : right),
    level: p?.usage ? 0.34 + 0.66 * (p.usage[key] / peak) : 0,
  }));
}

export function compactValue(key, n) {
  if (!Number.isFinite(n)) return "—";
  if (key === "cpu") return Math.round(n) + "%";
  if (n < 1e9) return Math.round(n / 1e6) + "M";
  return (n < 1e10 ? (n / 1e9).toFixed(1) : Math.round(n / 1e9)) + "G";
}
