// Kokonut's neutral surfaces, with the surrounding pane and status colors
// still coming from the person's theme.
export const icon = (name) => "mods/yuzora-chat/icons/" + name + ".svg";
export const inset = (width) => !width || width >= 740 ? 28 : width >= 460 ? 16 : 9;

// All pictures share a fixed 320 × 200 target. Only shrink it if the
// column is narrower. GPUI centers and fits the pixels inside this box.
export function inlineSize(width, bubble) {
  const room = Math.floor(bubble ? width * 0.85 - 30 : width);
  const w = Math.max(1, Math.min(320, room));
  return { w, h: Math.max(1, Math.round(w * 200 / 320)) };
}

export function palette(t) {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(t.background.slice(i, i + 2), 16));
  const dark = r * 0.2126 + g * 0.7152 + b * 0.0722 < 135;
  const shade = (light, night) => dark ? night : light;
  return {
    ...t, dark,
    foreground: shade("#27272a", "#e4e4e7"), muted: shade("#52525b", "#a1a1aa"),
    dim: shade("#71717a", "#91919c"), surface: shade("#ffffff", "#18181b"),
    raised: shade("#f4f4f5", "#27272a"), popover: shade("#ffffff", "#18181b"),
    hover: shade("#0000000d", "#ffffff16"), border: shade("#00000019", "#ffffff1a"),
    shell: shade("#0000000a", "#ffffff0d"), focus: shade("#00000033", "#ffffff40"),
    solid: shade("#18181b", "#fafafa"), solid_foreground: shade("#ffffff", "#18181b"),
    violet: shade("#7c3aed", "#a78bfa"), teal: shade("#0d9488", "#2dd4bf"),
    sky: shade("#0284c7", "#38bdf8"), orange: shade("#ea580c", "#fb923c"),
    danger: shade("#e11d48", "#fb7185"), warning: shade("#b45309", "#fbbf24"),
  };
}
