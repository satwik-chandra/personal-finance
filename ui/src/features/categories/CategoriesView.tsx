/**
 * Categories — ranked rows: name (+ rent / refund notes), spend bar with a
 * tick for last month, change vs last month, amount. Click drills into
 * Transactions.
 */

import type { DashboardPayload } from '../../lib/api'
import { eur, monthLabel, monthShort, pct } from '../../lib/api'
import type { AppState } from '../../state/useAppState'

interface Props {
  data: DashboardPayload
  state: AppState
  patch: (p: Partial<AppState>) => void
}

export function CategoriesView({ data, state, patch }: Props) {
  const monthData = data.months[state.month]
  const cats = state.typical ? monthData.typical.categories : monthData.categories
  const max = Math.max(...cats.map((c) => Math.max(c.amount, state.compare ? c.prev_amount : 0)), 1)
  const idx = data.meta.months.indexOf(state.month)
  const prevMonth = idx > 0 ? data.meta.months[idx - 1] : null

  return (
    <section className="card">
      <div className="card-head">
        <h2 className="card-title">Spending by category</h2>
        <span className="card-sub">
          {monthLabel(state.month)}
          {state.typical ? ' · one-offs excluded' : ''}
        </span>
        {state.compare && prevMonth && (
          <div className="card-head-end cat-legend">
            <span>
              <span className="tick-swatch" /> {monthShort(prevMonth)} spend
            </span>
          </div>
        )}
      </div>
      {cats.length === 0 && <p className="empty">No spending this month.</p>}
      <div className="cat-rows">
        {cats.map((c) => {
          const showDelta = state.compare && c.delta_pct !== null
          const notes: string[] = []
          if (c.name === 'Rent' && monthData.rent_offset > 0)
            notes.push(`${eur(monthData.rent_gross)} gross, less ${eur(monthData.rent_offset)} share`)
          if (c.refund_offset > 0) notes.push(`after ${eur(c.refund_offset)} refunds`)
          const d = c.delta_pct ?? 0
          return (
            <button
              key={c.name}
              className="cat-row"
              title={`See ${c.name} transactions`}
              onClick={() => patch({ view: 'transactions', category: c.name })}
            >
              <span className="cat-label">
                <span className="cat-name">{c.name}</span>
                {notes.length > 0 && <span className="cat-note">{notes.join(' · ')}</span>}
              </span>
              <span className="cat-bars">
                <span className="cat-bar cur" style={{ width: `${(Math.max(c.amount, 0) / max) * 100}%` }} />
                {state.compare && c.prev_amount > 0 && (
                  <span className="cat-prev-tick" style={{ left: `${(c.prev_amount / max) * 100}%` }} />
                )}
              </span>
              <span className="cat-delta">
                {showDelta && (
                  <span className={`delta ${Math.abs(d) < 0.5 ? 'flat' : d < 0 ? 'good' : 'bad'}`}>{pct(c.delta_pct)}</span>
                )}
              </span>
              <span className="mono cat-amount">{eur(c.amount)}</span>
            </button>
          )
        })}
      </div>
      <p className="footnote">Click a category to see its transactions.</p>
    </section>
  )
}
