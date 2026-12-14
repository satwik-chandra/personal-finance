/**
 * Budgets — per-category monthly targets vs actual (typical view, one-offs
 * excluded), over/under bars, and month-over-month pace.
 */

import type { DashboardPayload } from '../../lib/api'
import { eur, monthLabel, pct } from '../../lib/api'
import type { AppState } from '../../state/useAppState'

interface Props {
  data: DashboardPayload
  state: AppState
}

export function BudgetsView({ data, state }: Props) {
  const budgets = data.budgets?.[state.month] ?? null
  if (!budgets || budgets.length === 0) {
    return (
      <section className="card">
        <p className="empty">No budgets yet. Add targets to profile.yaml to see them here.</p>
      </section>
    )
  }

  const maxVal = Math.max(...budgets.map((b) => Math.max(b.actual, b.target)), 1)

  return (
    <section className="card">
      <div className="card-head">
        <h2 className="card-title">Budgets</h2>
        <span className="card-sub">{monthLabel(state.month)} · typical spend, one-offs excluded</span>
      </div>
      <div className="budget-rows">
        {budgets.map((b) => {
          const over = b.delta > 0.005
          const under = b.delta < -0.005
          return (
            <div key={b.category} className="budget-row">
              <span className="cat-label">
                <span className="cat-name">{b.category}</span>
                {b.target > 0 && (
                  <span className="cat-note">{b.usage_pct !== null ? pct(b.usage_pct).replace('+', '') : '—'} of target used</span>
                )}
              </span>
              <span className="cat-bars">
                {b.target > 0 && <span className="cat-bar target" style={{ width: `${(b.target / maxVal) * 100}%` }} />}
                <span
                  className={`cat-bar cur ${over ? 'over' : ''}`}
                  style={{ width: `${(Math.max(b.actual, 0) / maxVal) * 100}%` }}
                />
              </span>
              <span className="mono cat-amount">
                {b.target > 0 ? (
                  <>
                    {eur(b.actual)} <span className="subtle">/ {eur(b.target)}</span>
                  </>
                ) : (
                  eur(b.actual)
                )}
              </span>
              <span className="budget-status">
                {b.target > 0 ? (
                  <span className={`pill ${over ? 'bad' : under ? 'good' : ''}`}>
                    {over ? `${eur(Math.abs(b.delta))} over` : under ? `${eur(Math.abs(b.delta))} left` : 'on target'}
                  </span>
                ) : (
                  <span className="no-target">no target</span>
                )}
              </span>
            </div>
          )
        })}
      </div>
      <p className="footnote">
        Light bar is your target, solid bar is this month&rsquo;s spend. Categories with spend but no target
        are listed too. Edit targets in profile.yaml.
      </p>
    </section>
  )
}
