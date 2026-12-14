/**
 * Recurring — subscription list for the month (flags pinned top) plus the
 * recurring-vs-one-off share bar.
 */

import { useState } from 'react'
import type { DashboardPayload } from '../../lib/api'
import { eur, monthLabel } from '../../lib/api'
import type { AppState } from '../../state/useAppState'

interface Props {
  data: DashboardPayload
  state: AppState
  patch: (p: Partial<AppState>) => void
}

type SortMode = 'amount' | 'cadence'

export function RecurringView({ data, state, patch }: Props) {
  const [sort, setSort] = useState<SortMode>('amount')
  const monthData = data.months[state.month]
  const subs = [...monthData.subscriptions]
  subs.sort((a, b) =>
    sort === 'amount' ? b.amount - a.amount : a.cadence.localeCompare(b.cadence) || b.amount - a.amount,
  )
  // Flagged rows pinned to the top regardless of sort.
  subs.sort((a, b) => Number(b.flagged_new || b.flagged_price_change) - Number(a.flagged_new || a.flagged_price_change))

  const recurringPct = monthData.recurring_share_pct

  return (
    <div className="recurring-grid">
      <section className="card">
        <div className="card-head">
          <h2 className="card-title">Recurring charges</h2>
          <span className="card-sub">{monthLabel(state.month)}</span>
          <div className="card-head-end">
            <div className="seg" role="group" aria-label="Sort">
              <button className={`chip${sort === 'amount' ? ' active' : ''}`} onClick={() => setSort('amount')}>
                Amount
              </button>
              <button className={`chip${sort === 'cadence' ? ' active' : ''}`} onClick={() => setSort('cadence')}>
                Cadence
              </button>
            </div>
          </div>
        </div>
        {subs.length === 0 && <p className="empty">No recurring merchants detected this month.</p>}
        <div className="sub-rows">
          {subs.map((s) => {
            const flagged = s.flagged_new || s.flagged_price_change
            return (
              <button
                key={s.merchant_key}
                className="sub-row"
                title={`See ${s.merchant} transactions`}
                onClick={() => patch({ view: 'transactions', search: s.merchant })}
              >
                <span className="sub-avatar" aria-hidden>
                  {s.merchant[0]?.toUpperCase() ?? '?'}
                </span>
                <span className="sub-main">
                  <span className="sub-name">{s.merchant}</span>
                  <span className="sub-meta">
                    <span>
                      {s.category} · {s.cadence}
                    </span>
                    {s.flagged_new && <span className="pill good">New this month</span>}
                    {s.flagged_price_change && <span className="pill warn">Price change</span>}
                  </span>
                  {flagged && s.reasons.length > 0 && <span className="sub-reasons">{s.reasons.join(' · ')}</span>}
                </span>
                <span className="sub-amounts">
                  <span className="mono" style={{ fontWeight: 600 }}>{eur(s.amount)}</span>
                  {Math.round(s.typical_amount) !== Math.round(s.amount) && (
                    <span className="mono sub-typical">usually {eur(s.typical_amount)}</span>
                  )}
                </span>
              </button>
            )
          })}
        </div>
      </section>

      <section className="card">
        <div className="card-head">
          <h2 className="card-title">Share of expenses</h2>
        </div>
        <div className="share-big mono">{recurringPct.toFixed(0)}%</div>
        <span className="label">of this month&rsquo;s spending is recurring</span>
        <div
          className="share-bar"
          role="img"
          aria-label={`Recurring ${recurringPct.toFixed(1)}%, one-off ${(100 - recurringPct).toFixed(1)}%`}
        >
          <div className="share-seg recurring" style={{ width: `${Math.min(Math.max(recurringPct, 0), 100)}%` }} />
        </div>
        <div className="share-legend">
          <div>
            <span className="legend-dot" style={{ background: 'var(--accent)' }} />
            <span>Recurring</span>
            <b className="mono">{eur(monthData.recurring_total)}</b>
          </div>
          <div>
            <span className="legend-dot" style={{ background: 'rgba(243,239,245,0.25)' }} />
            <span>One-off</span>
            <b className="mono">{eur(monthData.one_off_total)}</b>
          </div>
        </div>
        <details className="explainer">
          <summary>How recurring is detected</summary>
          <p>
            Recurring means a merchant appearing in 3 or more months on a steady cadence (weekly,
            fortnightly, monthly or annual). A subscription still counts as recurring in a month where
            it was a one-off cost; the Exclude one-offs toggle uses flagged exceptions instead.
          </p>
        </details>
      </section>
    </div>
  )
}
