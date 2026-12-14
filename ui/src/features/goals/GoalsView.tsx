/**
 * Goals — emergency fund (months of income held), savings-rate target,
 * runway, and sinking funds for upcoming trips. All figures come from the
 * engine (profile.yaml targets × statement data) — nothing invented here.
 */

import type { DashboardPayload } from '../../lib/api'
import { eur, rate } from '../../lib/api'
import type { AppState } from '../../state/useAppState'

interface Props {
  data: DashboardPayload
  state: AppState
}

export function GoalsView({ data, state }: Props) {
  const goals = data.goals
  if (!goals) {
    return (
      <section className="card">
        <p className="empty">No profile.yaml found. Add one in the repo root to track goals.</p>
      </section>
    )
  }

  const fundPct = goals.emergency_fund_progress_pct
  const fundDone = goals.emergency_fund_balance >= goals.emergency_fund_target
  const rateTarget = goals.savings_rate_target_pct
  const rateNow = goals.trailing_savings_rate

  return (
    <div className="goals-grid">
      <section className="card">
        <div className="card-head">
          <h2 className="card-title">Emergency fund</h2>
          <span className="card-sub">target {goals.emergency_fund_months} months of income</span>
        </div>
        <div className="ring-wrap">
          <svg viewBox="0 0 120 120" className="goal-ring" role="img" aria-label={`Emergency fund at ${fundPct.toFixed(1)}%`}>
            <circle cx="60" cy="60" r="52" fill="none" stroke="rgba(243,239,245,.06)" strokeWidth="10" />
            <circle
              cx="60"
              cy="60"
              r="52"
              fill="none"
              stroke={fundDone ? 'var(--good)' : 'var(--accent)'}
              strokeWidth="10"
              strokeLinecap="round"
              strokeDasharray={`${(Math.min(fundPct, 100) / 100) * 2 * Math.PI * 52} ${2 * Math.PI * 52}`}
              transform="rotate(-90 60 60)"
              className="ring-anim"
            />
          </svg>
          <div className="ring-center">
            <div className="mono ring-pct">{fundPct.toFixed(0)}%</div>
            <div className="label">{fundDone ? 'funded' : 'of target'}</div>
          </div>
        </div>
        <div className="goal-rows">
          <div className="goal-row">
            <span>Held (Instant Access Savings)</span>
            <b className="mono">{eur(goals.emergency_fund_balance)}</b>
          </div>
          <div className="goal-row">
            <span>Target ({goals.emergency_fund_months} × median income)</span>
            <b className="mono">{eur(goals.emergency_fund_target)}</b>
          </div>
          <div className="goal-row dim">
            <span>Median monthly income used</span>
            <b className="mono">{eur(goals.median_monthly_income)}</b>
          </div>
          <div className="goal-row">
            <span>Runway at typical spend</span>
            <b className="mono">{goals.runway_months.toFixed(1)} mo</b>
          </div>
        </div>
      </section>

      <div className="goals-side">
        <section className="card">
          <div className="card-head">
            <h2 className="card-title">Savings rate</h2>
            <span className="card-sub">trailing average · target {rateTarget.toFixed(0)}%</span>
          </div>
          <div className="rate-now mono">{rate(rateNow)}</div>
          <div className="rate-track">
            <div className="share-bar">
              <div
                className={`share-seg ${rateNow !== null && rateNow >= rateTarget ? 'recurring' : 'shortfall'}`}
                style={{ width: `${Math.min(Math.max(rateNow ?? 0, 0), 100)}%` }}
              />
            </div>
            <span className="rate-target" style={{ left: `${Math.min(Math.max(rateTarget, 0), 100)}%` }} title={`Target ${rateTarget.toFixed(0)}%`} />
          </div>
          <p className="footnote">
            {rateNow === null
              ? 'No month with income yet — rate appears once a payslip lands.'
              : rateNow >= rateTarget
                ? `${rateNow.toFixed(1)}%, above your ${rateTarget.toFixed(0)}% target.`
                : `${(rateTarget - rateNow).toFixed(1)} pts short of your ${rateTarget.toFixed(0)}% target.`}
          </p>
        </section>

        <section className="card">
          <div className="card-head">
            <h2 className="card-title">Sinking funds</h2>
            <span className="card-sub">upcoming</span>
          </div>
          {goals.sinking_funds.length === 0 && <p className="empty">None declared in profile.yaml.</p>}
          <div className="fund-rows">
            {goals.sinking_funds.map((f) => (
              <div key={f.name} className="fund-row">
                <div className="fund-main">
                  <span className="fund-name">{f.name}</span>
                  <span className="label subtle">{f.month}</span>
                </div>
                <span className="mono">{eur(f.estimate_eur)}</span>
              </div>
            ))}
          </div>
          <p className="footnote">
            Estimates come from profile.yaml, not from your statements.
          </p>
        </section>
      </div>
      <span hidden>{state.month}</span>
    </div>
  )
}