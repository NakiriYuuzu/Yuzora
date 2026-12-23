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
  // Kokonut's zinc-900 and zinc-800 stand on its zinc-950 page: as far above a lighter one here.
  const above = (zinc, by) => "#" + [r, g, b].map((c, i) => Math.min(255, Math.max(parseInt(zinc.slice(2 * i, 2 * i + 2), 16), c + by)).toString(16).padStart(2, "0")).join("");
  const card = shade("#ffffff", above("18181b", 9)), raised = shade("#f4f4f5", above("27272a", 24));
  return {
    ...t, dark,
    foreground: shade("#27272a", "#e4e4e7"), muted: shade("#52525b", "#a1a1aa"),
    dim: shade("#71717a", "#91919c"), surface: card, raised, popover: card,
    hover: shade("#0000000d", "#ffffff16"), border: shade("#00000019", "#ffffff1a"),
    shell: shade("#0000000a", "#ffffff0d"), focus: shade("#00000033", "#ffffff40"),
    solid: shade("#18181b", "#fafafa"), solid_foreground: shade("#ffffff", "#18181b"),
    violet: shade("#7c3aed", "#a78bfa"), teal: shade("#0d9488", "#2dd4bf"),
    sky: shade("#0284c7", "#38bdf8"), orange: shade("#ea580c", "#fb923c"),
    danger: shade("#be123c", "#fb7185"), warning: shade("#92400e", "#fbbf24"),
    strong: shade("#18181b", "#f4f4f5"), faint: shade("#a1a1aa", "#71717a"),
    line: shade("#e4e4e7", "#3f3f46"), dot: shade("#d4d4d8", "#52525b"), thumb: shade("#ffffff", "#3f3f46"),
    emerald: shade("#047857", "#34d399"), blue: shade("#2563eb", "#60a5fa"),
    indigo: shade("#4f46e5", "#818cf8"), rose: "#f43f5e",
    // Marks that move, the same in both themes.
    glow: "#2dd4bf", teal500: "#14b8a6", spark: "#38bdf8",
    // A tool's outcome, and a thought once done and while it comes.
    result: shade("#52525b", "#d4d4d8"), thought: shade("#71717a", "#a1a1aa"), thinking: shade("#3f3f46", "#d4d4d8"),
    // How full the context is: nearly, and over.
    near: shade("#c2410c", "#fb923c"), full: shade("#dc2626", "#f87171"),
  };
}

// Digits that change while they show: Geist's are proportional, Geist Mono's are not.
export const MONO = "Geist Mono";

const KIND_ICON = { search: "search", read: "file", edit: "pencil", run: "terminal", ask: "chat" };
// A lookup on the web is a search, or a page read.
export const kindIcon = (kind, name) => kind === "web" ? /fetch|open|read/i.test(name) ? "file" : "search" : KIND_ICON[kind] ?? "tool";

// A kind of tool as a circle in the folded stack (bg, fg, ring) and as text (ink).
export function kindTint(t, kind, failed) {
  const shade = (light, night) => t.dark ? night : light;
  if (failed) return { bg: shade("#fff1f2", "#4c0519"), fg: t.rose, ring: t.rose + "4d", ink: t.rose };
  switch (kind) {
    case "search": case "web":
      return { bg: shade("#f0f9ff", "#082f49"), fg: shade("#0284c7", "#7dd3fc"), ring: shade("#0284c726", "#38bdf833"), ink: t.sky };
    case "read":
      return { bg: shade("#f5f3ff", "#2e1065"), fg: shade("#7c3aed", "#c4b5fd"), ring: shade("#7c3aed26", "#a78bfa33"), ink: t.violet };
    case "edit":
      return { bg: shade("#fff7ed", "#431407"), fg: shade("#ea580c", "#fdba74"), ring: shade("#ea580c26", "#fb923c33"), ink: t.orange };
    default:
      return { bg: t.surface, fg: t.dim, ring: t.border, ink: t.faint };
  }
}
