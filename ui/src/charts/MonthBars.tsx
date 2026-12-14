/**
 * Month bars — one or two series per month as rounded bars on a shared
 * axis. Used for income vs expenses (last 12 months around the active
 * month) and a merchant's monthly spend (whole statement). Hover shows a
 * tooltip, click jumps to the month, the active month is highlighted.
 */

import { useLayoutEffect, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { monthShort } from '../lib/api'

export interface BarSeries {
  key: string
  color: string
  values: number[]
}

interface Props {
  months: string[]
  series: BarSeries[]
  activeMonth: string
  height?: number
  onJump: (month: string) => void
  onHover: (e: React.MouseEvent, content: ReactNode) => void
  onLeave: () => void
  tip: (i: number) => ReactNode
}

function compact(v: number): string {
  const a = Math.abs(v)
  if (a >= 1000) return `€${(v / 1000).toFixed(a >= 10000 ? 0 : 1)}k`
  return `€${Math.round(v)}`
}

function niceStep(span: number): number {
  const raw = span / 3
  const mag = 10 ** Math.floor(Math.log10(raw || 1))
  const n = raw / mag
  return (n <= 1 ? 1 : n <= 2 ? 2 : n <= 2.5 ? 2.5 : n <= 5 ? 5 : 10) * mag
}

export function MonthBars({ months, series, activeMonth, height = 200, onJump, onHover, onLeave, tip }: Props) {
  const wrapRef = useRef<HTMLDivElement>(null)
  const [width, setWidth] = useState(0)
  const [hover, setHover] = useState<number | null>(null)

  useLayoutEffect(() => {
    const el = wrapRef.current
    if (!el) return
    const ro = new ResizeObserver((entries) => setWidth(Math.round(entries[0]?.contentRect.width ?? 0)))
    ro.observe(el)
    return () => ro.disconnect()
  }, [])

  const PAD_L = 44
  const PAD_R = 4
  const PAD_T = 8
  const PAD_B = 24
  const W = Math.max(width, 280)
  const H = height
  const plotW = W - PAD_L - PAD_R
  const plotH = H - PAD_T - PAD_B

  const maxVal = Math.max(1, ...series.flatMap((s) => s.values))
  const step = niceStep(maxVal)
  const max = Math.ceil(maxVal / step) * step
  const y = (v: number) => PAD_T + plotH - (Math.max(v, 0) / max) * plotH
  const grid: number[] = []
  for (let v = 0; v <= max + step / 2; v += step) grid.push(v)

  const slot = plotW / Math.max(months.length, 1)
  const groupW = Math.min(slot * 0.62, 34)
  const gap = series.length > 1 ? Math.max(1.5, groupW * 0.08) : 0
  const barW = Math.max(1.5, (groupW - gap * (series.length - 1)) / series.length)
  const r = Math.min(4, barW / 2)

  const maxLabels = Math.max(2, Math.floor(plotW / (months.length > 12 ? 58 : 44)))
  const every = Math.max(1, Math.ceil(months.length / maxLabels))

  return (
    <div ref={wrapRef}>
      <svg
        viewBox={`0 0 ${W} ${H}`}
        width={W}
        height={H}
        style={{ display: 'block', maxWidth: '100%' }}
        onMouseLeave={() => {
          setHover(null)
          onLeave()
        }}
      >
        {grid.map((v) => (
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
              {compact(v)}
            </text>
          </g>
        ))}

        {months.map((m, i) => {
          const cx = PAD_L + slot * i + slot / 2
          const active = m === activeMonth
          const dim = hover !== null ? hover !== i : false
          return (
            <g key={m} opacity={dim ? 0.45 : 1} style={{ transition: 'opacity 120ms ease' }}>
              {active && (
                <rect
                  x={cx - slot / 2 + 1}
                  y={PAD_T}
                  width={slot - 2}
                  height={plotH}
                  rx={6}
                  fill="rgba(243,239,245,0.05)"
                />
              )}
              {series.map((s, si) => {
                const v = s.values[i] ?? 0
                const top = y(v)
                const h = Math.max(PAD_T + plotH - top, v > 0 ? 2 : 0)
                const bx = cx - groupW / 2 + si * (barW + gap)
                return (
                  <path
                    key={s.key}
                    d={`M${bx},${top + h} V${top + r} Q${bx},${top} ${bx + r},${top} H${bx + barW - r} Q${bx + barW},${top} ${bx + barW},${top + r} V${top + h} Z`}
                    fill={s.color}
                  />
                )
              })}
              {i % every === (months.length - 1) % every && (
                <text
                  x={cx}
                  y={H - 6}
                  textAnchor="middle"
                  className="ax"
                  style={active ? { fill: 'var(--ink)', fontWeight: 600 } : undefined}
                >
                  {months.length > 12 && (m.endsWith('-01') || i < every)
                    ? `${monthShort(m)} ’${m.slice(2, 4)}`
                    : monthShort(m)}
                </text>
              )}
              <rect
                x={cx - slot / 2}
                y={PAD_T}
                width={slot}
                height={plotH + PAD_B}
                fill="transparent"
                style={{ cursor: 'pointer' }}
                onMouseMove={(e) => {
                  setHover(i)
                  onHover(e, tip(i))
                }}
                onClick={() => onJump(m)}
              />
            </g>
          )
        })}
      </svg>
    </div>
  )
}
