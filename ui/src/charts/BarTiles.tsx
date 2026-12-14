/**
 * Income-vs-expenses month tiles — two mini bars per month, hover tooltip,
 * click jumps month, active month glows.
 */

import type { DashboardPayload } from '../lib/api'
import { eur, monthShort } from '../lib/api'

interface BarTilesProps {
  data: DashboardPayload
  activeMonth: string
  onJump: (month: string) => void
  onHover: (e: React.MouseEvent, point: { label: string }) => void
  onLeave: () => void
}

export function BarTiles({ data, activeMonth, onJump, onHover, onLeave }: BarTilesProps) {
  const { trajectory } = data.overall
  const months = data.meta.months
  const maxVal = Math.max(...trajectory.flatMap((t) => [t.income, t.expenses]), 1)

  return (
    <div className="tiles" onMouseLeave={onLeave}>
      {months.map((m, i) => {
        const t = trajectory[i]
        const net = t.income - t.expenses
        return (
          <button
            key={m}
            className={`tile${m === activeMonth ? ' active' : ''}`}
            onMouseMove={(e) =>
              onHover(e, { label: `${m} — in ${eur(t.income)} · out ${eur(t.expenses)} · net ${eur(net)}` })
            }
            onClick={() => onJump(m)}
            aria-label={`${m}: income ${eur(t.income)}, expenses ${eur(t.expenses)}`}
          >
            <div className="tile-bars">
              <div className="tile-bar in" style={{ height: `${(t.income / maxVal) * 100}%` }} />
              <div className="tile-bar out" style={{ height: `${(t.expenses / maxVal) * 100}%` }} />
            </div>
            <span className="tile-label">{monthShort(m)}</span>
          </button>
        )
      })}
    </div>
  )
}
