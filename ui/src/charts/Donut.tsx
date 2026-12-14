/**
 * Donut chart — top-N categories + "Everything else", clickable slices
 * and legend, shared tooltip. Polar math ports the old dashboard's.
 */

import { chartColors, chartOther } from '../tokens'
import type { CategoryRow } from '../lib/api'
import { eur } from '../lib/api'

export interface DonutSlice {
  name: string
  value: number
  color: string
}

/** Top-5 categories + remainder; empty categories produce no slices. */
export function donutSlices(categories: CategoryRow[], total: number): DonutSlice[] {
  if (total <= 0) return []
  const positive = categories.filter((c) => c.amount > 0)
  const top = positive.slice(0, 5)
  const rest = positive.slice(5).reduce((sum, c) => sum + c.amount, 0)
  const slices: DonutSlice[] = top.map((c, i) => ({
    name: c.name,
    value: c.amount,
    color: chartColors[i % chartColors.length],
  }))
  if (rest > 0) slices.push({ name: 'Everything else', value: rest, color: chartOther })
  return slices
}

interface DonutProps {
  slices: DonutSlice[]
  onSelect?: (name: string) => void
  onHover: (e: React.MouseEvent, slice: DonutSlice) => void
  onLeave: () => void
}

export function Donut({ slices, onSelect, onHover, onLeave }: DonutProps) {
  const total = slices.reduce((s, x) => s + x.value, 0)
  const R = 74
  const C = 100 // viewBox center
  const GAP = slices.length > 1 ? 0.035 : 0 // rad between slices
  let angle = -Math.PI / 2

  const paths = slices.map((s) => {
    const frac = total > 0 ? s.value / total : 0
    const sweep = Math.max(frac * Math.PI * 2 - GAP, 0.001)
    const x1 = C + R * Math.cos(angle)
    const y1 = C + R * Math.sin(angle)
    const x2 = C + R * Math.cos(angle + sweep)
    const y2 = C + R * Math.sin(angle + sweep)
    const large = sweep > Math.PI ? 1 : 0
    const d = `M ${x1} ${y1} A ${R} ${R} 0 ${large} 1 ${x2} ${y2}`
    angle += sweep + GAP
    return { d, slice: s }
  })

  return (
    <svg
      viewBox="0 0 200 200"
      style={{ width: 'min(100%, 200px)', aspectRatio: '1', flexShrink: 0 }}
      role="img"
      aria-label="Spending by category"
    >
      <circle cx={C} cy={C} r={R} fill="none" stroke="rgba(243,239,245,.05)" strokeWidth={20} />
      {paths.map(({ d, slice }) => (
        <path
          key={slice.name}
          d={d}
          fill="none"
          stroke={slice.color}
          strokeWidth={20}
          strokeLinecap="butt"
          className="donut-slice"
          style={{ cursor: onSelect ? 'pointer' : 'default' }}
          onMouseMove={(e) => onHover(e, slice)}
          onMouseLeave={onLeave}
          onClick={() => onSelect?.(slice.name)}
        />
      ))}
      <text x={C} y={C - 8} textAnchor="middle" fill="var(--muted)" fontSize={11} fontFamily="var(--font-ui)">
        Spent
      </text>
      <text x={C} y={C + 14} textAnchor="middle" fill="var(--ink)" fontSize={20} fontWeight={600} fontFamily="var(--font-mono)" letterSpacing="-0.03em">
        {eur(total)}
      </text>
    </svg>
  )
}
