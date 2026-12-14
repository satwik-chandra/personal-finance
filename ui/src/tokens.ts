/**
 * Ledger design tokens — the single source of visual truth.
 * Palette: Onyx base, Lavender Mist ink, Tomato hero accent,
 * Indigo deep tints, Raspberry negative. Sans for words, mono for figures.
 */

export const colors = {
  // Base — Onyx background, Lavender Mist ink
  bg: '#0c120c',
  bgGlow: 'rgba(84, 13, 110, 0.30)',
  surface: 'rgba(243, 239, 245, 0.028)',
  surfaceDeep: 'rgba(6, 9, 7, 0.90)',
  surfaceSolid: '#101811',
  ink: '#f3eff5',
  inkSoft: '#d8d3de',
  muted: '#a29db0',
  faint: '#857f93',
  // Lines
  border: 'rgba(243, 239, 245, 0.10)',
  borderSoft: 'rgba(243, 239, 245, 0.055)',
  // Accents — Tomato hero, Indigo deep tint, Raspberry negative
  accent: '#fc5130',
  accentSoft: '#ff7a5c',
  accentDeep: '#c23e21',
  indigo: '#540d6e',
  indigoLight: '#9d5cc8',
  indigoSoft: 'rgba(84, 13, 110, 0.35)',
  // Semantics (state colors sit outside the brand palette)
  good: '#4ade80',
  goodSoft: 'rgba(74, 222, 128, 0.14)',
  bad: '#d52941',
  badSoft: 'rgba(213, 41, 65, 0.16)',
  warning: '#e8a33d',
  warningSoft: 'rgba(232, 163, 61, 0.14)',
  infoSoft: 'rgba(252, 81, 48, 0.12)',
} as const

/** Chart series palette — Tomato leads, Indigo light for contrast on Onyx. */
export const chartColors = [
  '#fc5130',
  '#9d5cc8',
  '#f3eff5',
  '#d52941',
  '#6b5b7a',
] as const
export const chartOther = '#4a4054'

export const fonts = {
  ui: "'Plus Jakarta Sans', system-ui, sans-serif",
  mono: "'IBM Plex Mono', ui-monospace, monospace",
} as const

/** Type scale — figures in mono, everything else in sans. */
export const type = {
  display: '32px',
  kpi: '26px',
  title: '20px',
  heading: '15px',
  body: '14px',
  small: '13px',
  micro: '12px',
} as const

/** 4pt base grid; layout gaps on the 8pt grid. */
export const space = {
  xs: '4px',
  sm: '8px',
  md: '16px',
  lg: '24px',
  xl: '32px',
  xxl: '48px',
} as const

/** One radius scale: controls 8, cards 14. */
export const radius = {
  sm: '6px',
  md: '8px',
  lg: '14px',
  pill: '999px',
} as const

/** Motion: micro-feedback ~100ms, transitions 200–300ms. */
export const motion = {
  fast: '100ms',
  transition: '220ms',
  slow: '300ms',
  ease: 'cubic-bezier(0.22, 1, 0.36, 1)',
} as const

export const layout = {
  contentMax: '1240px',
} as const
