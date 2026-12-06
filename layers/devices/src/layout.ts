export type TileSize = 's' | 'm' | 'l'

const WIDTH: Record<TileSize, number> = { s: 138, m: 184, l: 248 }
const GAP = 8
/** Header and footer of a tile, with room for one row of SIM chips. */
const CHROME = 102
/** Height of a phone screen relative to its width. */
const ASPECT = 1.95

export interface GridLayout {
  columns: number
  rows: number
  tileHeight: number
  rowHeight: number
}

/** Columns that fit and the resulting tile height. */
export function gridLayout(width: number, count: number, size: TileSize): GridLayout {
  const columns = Math.max(1, Math.floor((width + GAP) / (WIDTH[size] + GAP)))
  const tileWidth = Math.max(0, (width - GAP * (columns - 1)) / columns)
  const tileHeight = Math.round(Math.min(tileWidth, WIDTH[size] * 1.3) * ASPECT) + CHROME
  return { columns, rows: Math.ceil(count / columns), tileHeight, rowHeight: tileHeight + GAP }
}
