// The database panes' grid colors, from the theme.
import { tokens } from "yuzora:core";

/** The DataGrid's colors, from the person's theme (and Yuzora's tokens for what it has no name for). */
export function gridColors(th) {
  const db = tokens().database;
  return {
    foreground: th.foreground, muted: th.muted, dim: th.dim, divider: th.divider ?? th.border,
    header: th.raised, hover: th.hover, selected: th.selected, accent: th.accent,
    editedRow: db.edited_row, warning: th.blocked, error: db.error, button: th.accent, buttonText: th.accent_foreground,
    buttonBorder: th.input, background: th.background,
  };
}
