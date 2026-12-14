/**
 * Trend chart — smooth area over months for three metrics (savings
 * balance, savings rate, monthly expenses). Quiet gridlines, thinned x
 * labels, hover crosshair with a month-over-month tooltip, click to jump.
 * Width tracks its container (ResizeObserver); the parent slices the
 * range (6M / 1Y / All).
 */

import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import type { DashboardPayload } from '../lib/api'
import { eur, eurDelta, monthLabel, monthShort, rate } from '../lib/api'

export type TrendMetric = 'balance' | 'rate' | 'expenses'

interface TrendProps {
  data: DashboardPayload
  metric: TrendMetric
  activeMonth: string
  onJump: (month: string) => void
  onHover: (e: React.MouseEvent, content: ReactNode) => void
  onLeave: () => void
  height?: number
  /** Slice the last N months (0 / undefined = all). */
  range?: number
}

/** Compact axis label: €12.5k / 45% / €320 */
function compact(v: number, metric: TrendMetric): string {
  if (metric === 'rate') return `${Math.round(v)}%`
  const a = Math.abs(v)
  if (a >= 1000) return `€${(v / 1000).toFixed(a >= 10000 ? 0 : 1)}k`
  return `€${Math.round(v)}`
}

/** "Nice" tick step for ~4 gridlines. */
function niceStep(span: number): number {
  const raw = span / 5
  const mag = 10 ** Math.floor(Math.log10(raw || 1))
  const n = raw / mag
  return (n <= 1 ? 1 : n <= 2 ? 2 : n <= 2.5 ? 2.5 : n <= 5 ? 5 : 10) * mag
}

/** Monotone-ish Catmull-Rom → cubic bezier, y clamped to neighbours so the
 *  curve never overshoots below zero or above a peak. */
function smoothPath(pts: { x: number; y: number }[]): string {
  if (pts.length === 0) return ''
  if (pts.length < 3) return pts.map((p, i) => `${i ? 'L' : 'M'}${p.x},${p.y}`).join(' ')
  const clamp = (v: number, a: number, b: number) => Math.min(Math.max(v, Math.min(a, b)), Math.max(a, b))
  let d = `M${pts[0].x},${pts[0].y}`
  for (let i = 0; i < pts.length - 1; i++) {
    const p0 = pts[Math.max(0, i - 1)]
    const p1 = pts[i]
    const p2 = pts[i + 1]
    const p3 = pts[Math.min(pts.length - 1, i + 2)]
    const c1x = p1.x + (p2.x - p0.x) / 6
    const c1y = clamp(p1.y + (p2.y - p0.y) / 6, p1.y, p2.y)
    const c2x = p2.x - (p3.x - p1.x) / 6
    const c2y = clamp(p2.y - (p3.y - p1.y) / 6, p1.y, p2.y)
    d += `C${c1x},${c1y} ${c2x},${c2y} ${p2.x},${p2.y}`
  }
  return d
}

export function TrendArea({ data, metric, activeMonth, onJump, onHover, onLeave, height = 260, range }: TrendProps) {
  const H = height
  const wrapRef = useRef<HTMLDivElement>(null)
  const [width, setWidth] = useState(0)
  const [hoverIdx, setHoverIdx] = useState<number | null>(null)

  useLayoutEffect(() => {
    const el = wrapRef.current
    if (!el) return
    const ro = new ResizeObserver((entries) => setWidth(Math.round(entries[0]?.contentRect.width ?? 0)))
    ro.observe(el)
    return () => ro.disconnect()
  }, [])

  useEffect(() => setHoverIdx(null), [metric, range, activeMonth])

  const allMonths = data.meta.months
  const { trajectory } = data.overall
  if (trajectory.length === 0 || allMonths.length === 0) return <div ref={wrapRef} />

  // Savings balance: month-end Deposit balance, carried forward.
  let lastBalance = 0
  const carriedAll = allMonths.map((m) => {
    const b = data.months[m].balances_month_end.Deposit ?? 0
    if (b !== 0) lastBalance = b
    return lastBalance
  })
  const ratesAll = trajectory.map((t) => t.savings_rate ?? 0)
  const expensesAll = trajectory.map((t) => t.expenses)
  const seriesAll = metric === 'balance' ? carriedAll : metric === 'rate' ? ratesAll : expensesAll

  const n = range && range > 0 ? Math.min(range, allMonths.length) : allMonths.length
  const start = allMonths.length - n
  const months = allMonths.slice(start)
  const series = seriesAll.slice(start)

  const fmt = (v: number) => (metric === 'rate' ? rate(v) : eur(v))
  const tip = (i: number): ReactNode => {
    const gi = start + i
    const cur = metric === 'rate' ? trajectory[gi].savings_rate : seriesAll[gi]
    const prev = gi > 0 ? (metric === 'rate' ? trajectory[gi - 1].savings_rate : seriesAll[gi - 1]) : null
    let change: ReactNode = null
    if (prev !== null && cur !== null) {
      const d = cur - prev
      const good = metric === 'expenses' ? d < 0 : d > 0
      const txt = metric === 'rate' ? `${d >= 0 ? '+' : '−'}${Math.abs(d).toFixed(1)} pts` : eurDelta(d)
      change = (
        <div className="tip-row">
          <span className="tip-key">vs {monthShort(allMonths[gi - 1])}</span>
          <span className={`delta ${Math.abs(d) < 0.5 ? 'flat' : good ? 'good' : 'bad'}`}>{txt}</span>
        </div>
      )
    }
    return (
      <>
        <div className="tip-title">{monthLabel(months[i])}</div>
        <div className="tip-row">
          <span className="tip-key">{TREND_METRICS.find((m) => m.id === metric)?.label}</span>
          <b className="mono">{cur === null ? '—' : fmt(cur)}</b>
        </div>
        {change}
      </>
    )
  }

  const PAD_L = 44
  const PAD_R = 8
  const PAD_T = 12
  const PAD_B = 26
  const W = Math.max(width, 320)
  const plotW = Math.max(W - PAD_L - PAD_R, 10)
  const plotH = Math.max(H - PAD_T - PAD_B, 10)

  const dataMin = Math.min(...series)
  const dataMax = Math.max(...series)
  const lo = metric === 'expenses' || metric === 'balance' ? Math.min(0, dataMin) : Math.min(0, dataMin)
  const step = niceStep((dataMax - lo) || 1)
  const min = Math.floor(lo / step) * step
  const max = Math.ceil((dataMax || step) / step) * step
  const span = max - min || 1
  const x = (i: number) => PAD_L + (series.length === 1 ? plotW / 2 : (i / (series.length - 1)) * plotW)
  const y = (v: number) => PAD_T + plotH - ((v - min) / span) * plotH

  const pts = series.map((v, i) => ({ x: x(i), y: y(v) }))
  const line = smoothPath(pts)
  const baseY = y(Math.max(min, 0))
  const area = `${line} L${pts[pts.length - 1].x},${baseY} L${pts[0].x},${baseY} Z`
  const activeIdx = months.indexOf(activeMonth)

  const gridVals: number[] = []
  for (let v = min; v <= max + step / 2; v += step) gridVals.push(v)

  // Thin x labels to ~1 per 70px, always including the last month; show
  // the year on January (or the first label) so long ranges stay legible.
  const maxLabels = Math.max(2, Math.floor(plotW / 70))
  const every = Math.max(1, Math.ceil(months.length / maxLabels))
  const xLabelIdx: number[] = []
  for (let i = months.length - 1; i >= 0; i -= every) xLabelIdx.unshift(i)
  const xLabel = (i: number) => {
    const [yy, mm] = months[i].split('-')
    return mm === '01' || i === xLabelIdx[0] || every >= 12 ? `${monthShort(months[i])} ’${yy.slice(2)}` : monthShort(months[i])
  }

  const crossIdx = hoverIdx ?? (activeIdx >= 0 ? activeIdx : null)
  const gradId = `trendFill-${metric}`

  return (
    <div ref={wrapRef} className="trend-wrap">
      <svg
        viewBox={`0 0 ${W} ${H}`}
        width={W}
        height={H}
        style={{ display: 'block', maxWidth: '100%' }}
        onMouseLeave={() => {
          setHoverIdx(null)
          onLeave()
        }}
      >
        <defs>
          <linearGradient id={gradId} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0%" stopColor="var(--accent)" stopOpacity={0.32} />
            <stop offset="70%" stopColor="var(--accent)" stopOpacity={0.06} />
            <stop offset="100%" stopColor="var(--accent)" stopOpacity={0} />
          </linearGradient>
          <filter id="lineGlow" x="-5%" y="-20%" width="110%" height="140%">
            <feGaussianBlur stdDeviation="4" result="b" />
            <feMerge>
              <feMergeNode in="b" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
        </defs>

        {gridVals.map((v) => (
          <g key={v}>
            <line
              x1={PAD_L}
              x2={PAD_L + plotW}
              y1={y(v)}
              y2={y(v)}
              stroke={v === 0 ? 'var(--border)' : 'var(--border-soft)'}
              strokeDasharray={v === 0 ? undefined : '2 5'}
            />
            <text x={PAD_L - 10} y={y(v) + 4} textAnchor="end" className="ax">
              {compact(v, metric)}
            </text>
          </g>
        ))}

        {xLabelIdx.map((i) => (
          <text
            key={months[i]}
            x={x(i)}
            y={H - 6}
            textAnchor={i === months.length - 1 ? 'end' : i === 0 ? 'start' : 'middle'}
            className="ax"
          >
            {xLabel(i)}
          </text>
        ))}

        <path d={area} fill={`url(#${gradId})`} />
        <path
          key={`${metric}-${range}`}
          d={line}
          fill="none"
          stroke="var(--accent)"
          strokeWidth={2.25}
          strokeLinecap="round"
          strokeLinejoin="round"
          filter="url(#lineGlow)"
          className="trend-line"
        />

        {crossIdx !== null && (
          <g pointerEvents="none">
            <line
              x1={x(crossIdx)}
              x2={x(crossIdx)}
              y1={PAD_T}
              y2={baseY}
              stroke="var(--ink)"
              strokeOpacity={hoverIdx !== null ? 0.3 : 0.14}
              strokeDasharray="3 4"
            />
            <circle cx={x(crossIdx)} cy={y(series[crossIdx])} r={9} fill="var(--accent)" fillOpacity={0.18} />
            <circle cx={x(crossIdx)} cy={y(series[crossIdx])} r={4.5} fill="var(--ink)" stroke="var(--accent)" strokeWidth={2} />
          </g>
        )}

        {series.map((_, i) => (
          <rect
            key={months[i]}
            x={x(i) - plotW / (2 * Math.max(series.length - 1, 1))}
            y={PAD_T}
            width={plotW / Math.max(series.length - 1, 1)}
            height={plotH}
            fill="transparent"
            style={{ cursor: 'pointer' }}
            onMouseMove={(e) => {
              setHoverIdx(i)
              onHover(e, tip(i))
            }}
            onClick={() => onJump(months[i])}
          />
        ))}
      </svg>
    </div>
  )
}

export const TREND_METRICS: { id: TrendMetric; label: string }[] = [
  { id: 'balance', label: 'Savings balance' },
  { id: 'rate', label: 'Savings rate' },
  { id: 'expenses', label: 'Monthly expenses' },
]
