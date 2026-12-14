/**
 * Overview — read top to bottom by importance: the month's insight in one
 * line, then the savings trend beside where the money went, then income vs
 * expenses for the year around the active month beside account balances.
 * Everything else is one click away (drill-downs, details toggles).
 */

import { useState } from 'react'
import type { DashboardPayload } from '../../lib/api'
import { eur, monthLabel, monthShort, rate } from '../../lib/api'
import { Tooltip, useTooltip } from '../../components/Tooltip'
import { Donut, donutSlices } from '../../charts/Donut'
import { MonthBars } from '../../charts/MonthBars'
import { TrendArea, TREND_METRICS } from '../../charts/TrendArea'
import type { TrendMetric } from '../../charts/TrendArea'
import type { AppState } from '../../state/useAppState'

interface Props {
  data: DashboardPayload
  state: AppState
  patch: (p: Partial<AppState>) => void
}

const RANGES: [string, number][] = [
  ['6M', 6],
  ['1Y', 12],
  ['All', 0],
]

const INCOME_COLOR = 'var(--accent)'
const EXPENSE_COLOR = 'var(--indigo-light)'

export function OverviewView({ data, state, patch }: Props) {
  const [metric, setMetric] = useState<TrendMetric>('balance')
  const [range, setRange] = useState(12)
  const [showBullets, setShowBullets] = useState(false)
  const { tip, show, hide } = useTooltip()

  const { meta, overall } = data
  const monthData = data.months[state.month]
  const cats = state.typical ? monthData.typical.categories : monthData.categories
  const total = state.typical ? monthData.typical.expenses : monthData.expenses
  const slices = donutSlices(cats, total)
  const sliceTotal = slices.reduce((s, x) => s + x.value, 0)
  const insight = data.insights.months[state.month]

  const heroValue =
    metric === 'balance'
      ? eur(monthData.balances_month_end.Deposit ?? 0)
      : metric === 'rate'
        ? rate(state.typical ? monthData.typical.savings_rate : monthData.savings_rate)
        : eur(state.typical ? monthData.typical.expenses : monthData.expenses)

  const drillToCategory = (name: string) => {
    patch({ view: 'transactions', category: name === 'Everything else' ? '' : name })
  }

  // Income vs expenses: a 12-month window that keeps the active month in view.
  const activeIdx = meta.months.indexOf(state.month)
  const end = Math.min(meta.months.length - 1, Math.max(activeIdx + 2, 11))
  const startIdx = Math.max(0, end - 11)
  const winMonths = meta.months.slice(startIdx, end + 1)
  const winTraj = overall.trajectory.slice(startIdx, end + 1)
  const winIncome = winTraj.reduce((s, t) => s + t.income, 0)
  const winExpenses = winTraj.reduce((s, t) => s + t.expenses, 0)

  // Accounts: current balances, largest first.
  const accounts = Object.entries(overall.current_balance)
    .map(([product, balance]) => ({ name: meta.product_display_names[product] ?? product, balance }))
    .sort((a, b) => b.balance - a.balance)
  const positiveTotal = accounts.reduce((s, a) => s + Math.max(a.balance, 0), 0)
  const accountColors = ['var(--accent)', 'var(--indigo-light)', 'var(--ink-soft)', 'var(--faint)']

  return (
    <div className="overview-grid">
      <Tooltip tip={tip} />

      {insight && (
        <section className="card insight-card">
          <div className="insight-main">
            <span className="insight-tag">This month</span>
            <p className="insight-headline">{insight.headline}</p>
            {insight.bullets.length > 0 && (
              <button
                className="link-btn"
                aria-expanded={showBullets}
                onClick={() => setShowBullets((v) => !v)}
              >
                {showBullets ? 'Hide details' : `${insight.bullets.length} more`}
              </button>
            )}
          </div>
          {showBullets && (
            <ul className="insight-bullets">
              {insight.bullets.map((b, i) => (
                <li key={i}>{b}</li>
              ))}
            </ul>
          )}
        </section>
      )}

      <section className="card trend-card">
        <div className="card-head">
          <div className="seg" role="group" aria-label="Trend metric">
            {TREND_METRICS.map((m) => (
              <button
                key={m.id}
                className={`chip${metric === m.id ? ' active' : ''}`}
                aria-pressed={metric === m.id}
                onClick={() => setMetric(m.id)}
              >
                {m.label}
              </button>
            ))}
          </div>
          <div className="card-head-end">
            <div className="seg" role="group" aria-label="Trend range">
              {RANGES.map(([lbl, n]) => (
                <button
                  key={lbl}
                  className={`chip${range === n ? ' active' : ''}`}
                  aria-pressed={range === n}
                  onClick={() => setRange(n)}
                >
                  {lbl}
                </button>
              ))}
            </div>
          </div>
        </div>
        <div className="hero-readout">
          <span className="hero-value mono">{heroValue}</span>
          <span className="card-sub">
            {monthLabel(state.month)}
            {state.typical ? ' · one-offs excluded' : ''}
          </span>
        </div>
        <TrendArea
          data={data}
          metric={metric}
          activeMonth={state.month}
          height={320}
          range={range}
          onJump={(m) => patch({ month: m })}
          onHover={show}
          onLeave={hide}
        />
      </section>

      <section className="card donut-card">
        <div className="card-head">
          <h2 className="card-title">Where it went</h2>
          <span className="card-sub">{monthShort(state.month)}</span>
        </div>
        {slices.length === 0 ? (
          <p className="empty">No spending this month.</p>
        ) : (
          <div className="donut-body">
            <Donut
              slices={slices}
              onSelect={drillToCategory}
              onHover={(e, s) =>
                show(
                  e,
                  <>
                    <div className="tip-title">{s.name}</div>
                    <div className="tip-row">
                      <b className="mono">{eur(s.value)}</b>
                      <span className="tip-key">{share(s.value, sliceTotal)}</span>
                    </div>
                  </>,
                )
              }
              onLeave={hide}
            />
            <div className="donut-legend">
              {slices.map((s) => (
                <button
                  key={s.name}
                  className="legend-row"
                  title={`See ${s.name} transactions`}
                  onClick={() => drillToCategory(s.name)}
                >
                  <span className="legend-dot" style={{ background: s.color }} />
                  <span className="legend-name">{s.name}</span>
                  <span className="mono legend-amount">{eur(s.value)}</span>
                  <span className="mono legend-pct">{share(s.value, sliceTotal)}</span>
                </button>
              ))}
            </div>
          </div>
        )}
      </section>

      <section className="card bars-card">
        <div className="card-head">
          <h2 className="card-title">Income vs expenses</h2>
          <span className="card-sub">
            {monthShort(winMonths[0])} {winMonths[0].slice(0, 4)} – {monthShort(winMonths[winMonths.length - 1])}{' '}
            {winMonths[winMonths.length - 1].slice(0, 4)}
          </span>
          <div className="card-head-end legend-inline">
            <span>
              <span className="legend-dot" style={{ background: INCOME_COLOR }} /> In{' '}
              <b className="mono">{eur(winIncome)}</b>
            </span>
            <span>
              <span className="legend-dot" style={{ background: EXPENSE_COLOR }} /> Out{' '}
              <b className="mono">{eur(winExpenses)}</b>
            </span>
          </div>
        </div>
        <MonthBars
          months={winMonths}
          series={[
            { key: 'in', color: INCOME_COLOR, values: winTraj.map((t) => t.income) },
            { key: 'out', color: EXPENSE_COLOR, values: winTraj.map((t) => t.expenses) },
          ]}
          activeMonth={state.month}
          height={210}
          onJump={(m) => patch({ month: m })}
          onHover={show}
          onLeave={hide}
          tip={(i) => {
            const t = winTraj[i]
            const net = t.income - t.expenses
            return (
              <>
                <div className="tip-title">{monthLabel(winMonths[i])}</div>
                <div className="tip-row">
                  <span className="tip-key">
                    <span className="legend-dot" style={{ background: INCOME_COLOR }} />
                    Income
                  </span>
                  <b className="mono">{eur(t.income)}</b>
                </div>
                <div className="tip-row">
                  <span className="tip-key">
                    <span className="legend-dot" style={{ background: EXPENSE_COLOR }} />
                    Expenses
                  </span>
                  <b className="mono">{eur(t.expenses)}</b>
                </div>
                <div className="tip-row">
                  <span className="tip-key">Net</span>
                  <span className={`delta ${net >= 0 ? 'good' : 'bad'}`}>{eur(net)}</span>
                </div>
              </>
            )
          }}
        />
      </section>

      <section className="card accounts-card">
        <div className="card-head">
          <h2 className="card-title">Accounts</h2>
          <span className="card-sub">today</span>
        </div>
        <div className="accounts-total mono">{eur(overall.total_balance)}</div>
        {positiveTotal > 0 && (
          <div className="alloc-bar" role="img" aria-label="Balance split by account">
            {accounts
              .filter((a) => a.balance > 0)
              .map((a, i) => (
                <span
                  key={a.name}
                  style={{ width: `${(a.balance / positiveTotal) * 100}%`, background: accountColors[i % accountColors.length] }}
                />
              ))}
          </div>
        )}
        <div className="account-rows">
          {accounts.map((a, i) => (
            <div key={a.name} className="account-row">
              <span className="legend-dot" style={{ background: a.balance > 0 ? accountColors[i % accountColors.length] : 'var(--border)' }} />
              <span className="account-name">{a.name}</span>
              <span className="mono">{eur(a.balance)}</span>
            </div>
          ))}
        </div>
      </section>
    </div>
  )
}

/** Share of total, unsigned: "41.9%". */
function share(value: number, total: number): string {
  if (total <= 0) return '—'
  return `${((value / total) * 100).toFixed(1)}%`
}
