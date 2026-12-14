/**
 * Shared mouse-following tooltip for charts. One instance per chart;
 * controlled via a state hook — no global singleton.
 */

import { useCallback, useState } from 'react'
import type { ReactNode } from 'react'

export interface ChartTip {
  x: number
  y: number
  content: ReactNode
}

export function useTooltip() {
  const [tip, setTip] = useState<ChartTip | null>(null)
  const show = useCallback(
    (e: { clientX: number; clientY: number }, content: ReactNode) => {
      setTip({ x: e.clientX, y: e.clientY, content })
    },
    [],
  )
  const hide = useCallback(() => setTip(null), [])
  return { tip, show, hide }
}

export function Tooltip({ tip }: { tip: ChartTip | null }) {
  if (!tip) return null
  return (
    <div
      className="chart-tip"
      style={{
        position: 'fixed',
        left: tip.x > window.innerWidth - 260 ? undefined : tip.x + 14,
        right: tip.x > window.innerWidth - 260 ? window.innerWidth - tip.x + 14 : undefined,
        top: tip.y + 14,
        pointerEvents: 'none',
        zIndex: 50,
      }}
    >
      {tip.content}
    </div>
  )
}
