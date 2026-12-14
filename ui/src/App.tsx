import { useEffect, useState } from 'react'
import { fetchDashboard, eur, eurDelta, monthShort, rate } from './lib/api'
import type { DashboardPayload } from './lib/api'
import { useAppState, VIEWS } from './state/useAppState'
import type { ViewName } from './state/useAppState'
import { useCountUp } from './state/useCountUp'
import { MonthPicker } from './components/MonthPicker'
import { OverviewView } from './features/overview/OverviewView'
import { CategoriesView } from './features/categories/CategoriesView'
import { RecurringView } from './features/recurring/RecurringView'
import { TransactionsView } from './features/transactions/TransactionsView'
import { MerchantsView } from './features/merchants/MerchantsView'
import { TaxView } from './features/tax/TaxView'
import { GoalsView } from './features/goals/GoalsView'
import { BudgetsView } from './features/budgets/BudgetsView'

const NAV_LABELS: Record<ViewName, string> = {
  overview: 'Overview',
  categories: 'Categories',
  recurring: 'Recurring',
  transactions: 'Transactions',
  merchants: 'Merchants',
  tax: 'Tax',
  goals: 'Goals',
  budgets: 'Budgets',
}

function Loading() {
  return (
    <div className="state-msg">
      <div>
        <div className="spin" style={{ margin: '0 auto 16px' }} />
        Crunching statements…
      </div>
    </div>
  )
}

function ErrorState({ message }: { message: string }) {
  return (
    <div className="state-msg error">
      <div>
        Couldn’t reach the Ledger engine: {message}
        <br />
        <span style={{ color: 'var(--muted)' }}>
          Is <code>ledger</code> running? Start it with <code>budget</code> or{' '}
          <code>cargo run -p server</code>.
        </span>
      </div>
    </div>
  )
}

export default function App() {
  const [data, setData] = useState<DashboardPayload | null>(null)
  const [error, setError] = useState<string | null>(null)

  useEffect(() => {
    let cancelled = false
    fetchDashboard()
      .then((d) => !cancelled && setData(d))
      .catch((e: unknown) => !cancelled && setError(e instanceof Error ? e.message : String(e)))
    return () => {
      cancelled = true
    }
  }, [])

  // Watch mode: the engine refreshes the payload when statements/configs
  // change; poll quietly so the UI follows without a manual reload.
  useEffect(() => {
    const refetch = () => {
      fetchDashboard()
        .then((d) => setData(d))
        .catch(() => {}) // transient errors keep the last good payload
    }
    const onVisible = () => {
      if (document.visibilityState === 'visible') refetch()
    }
    const timer = window.setInterval(refetch, 15000)
    document.addEventListener('visibilitychange', onVisible)
    return () => {
      window.clearInterval(timer)
      document.removeEventListener('visibilitychange', onVisible)
    }
  }, [])

  const { state, patch, shiftMonth } = useAppState(data)

  if (error) return <ErrorState message={error} />
  if (!data) return <Loading />

  const { meta, months: byMonth } = data
  const monthData = byMonth[state.month]
  // Month seeds from the payload in an effect; render nothing until valid.
  if (!monthData) return <Loading />

  const monthIdx = meta.months.indexOf(state.month)
  const prevData = monthIdx > 0 ? byMonth[meta.months[monthIdx - 1]] : null

  // Typical (exclude one-offs) swaps the headline figures.
  const income = monthData.income
  const expenses = state.typical ? monthData.typical.expenses : monthData.expenses
  const net = state.typical ? monthData.typical.net : monthData.net
  const savings = state.typical ? monthData.typical.savings_rate : monthData.savings_rate

  const kpis = [
    {
      label: 'Income',
      num: income,
      fmt: (v: number | null) => eur(v ?? 0),
      delta: prevData ? income - prevData.income : null,
    },
    {
      label: 'Expenses',
      num: expenses,
      fmt: (v: number | null) => eur(v ?? 0),
      delta: prevData ? expenses - (state.typical ? prevData.typical.expenses : prevData.expenses) : null,
    },
    {
      label: 'Net saved',
      num: net,
      fmt: (v: number | null) => eur(v ?? 0),
      delta: prevData ? net - (state.typical ? prevData.typical.net : prevData.net) : null,
    },
    {
      label: 'Savings rate',
      num: savings,
      fmt: rate,
      delta:
        prevData && savings !== null
          ? savings - (state.typical ? (prevData.typical.savings_rate ?? 0) : (prevData.savings_rate ?? 0))
          : null,
      isRate: true,
    },
  ]

  return (
    <div className="app">
      <header className="topbar">
        <div className="brand">
          <div className="brand-mark">L</div>
          <div className="brand-name">Ledger</div>
        </div>

        <nav className="nav" aria-label="Views">
          {VIEWS.map((v) => (
            <button
              key={v}
              className={`nav-item${state.view === v ? ' active' : ''}`}
              aria-current={state.view === v ? 'page' : undefined}
              onClick={() => patch({ view: v })}
            >
              {NAV_LABELS[v]}
            </button>
          ))}
        </nav>

        <div className="spacer" />

        <div className="topbar-controls">
          <button
            className={`btn${state.compare ? ' on' : ''}`}
            aria-pressed={state.compare}
            title="Show change vs the previous month"
            onClick={() => patch({ compare: !state.compare })}
          >
            <span className="dot" aria-hidden />
            Compare
          </button>
          <button
            className={`btn${state.typical ? ' on' : ''}`}
            aria-pressed={state.typical}
            disabled={monthData.exceptions.length === 0}
            title={
              monthData.exceptions.length === 0
                ? 'No one-offs flagged this month'
                : `Excludes ${monthData.exceptions.length} flagged one-off(s)`
            }
            onClick={() => patch({ typical: !state.typical })}
          >
            <span className="dot" aria-hidden />
            Exclude one-offs
            {monthData.exceptions.length > 0 && <span className="subtle">{monthData.exceptions.length}</span>}
          </button>
          <span className="divider-v" aria-hidden />
          <div className="month-nav">
            <button
              className="icon-btn"
              aria-label="Previous month"
              disabled={monthIdx <= 0}
              onClick={() => shiftMonth(-1)}
            >
              ‹
            </button>
            <MonthPicker months={meta.months} value={state.month} onPick={(m) => patch({ month: m })} />
            <button
              className="icon-btn"
              aria-label="Next month"
              disabled={monthIdx >= meta.months.length - 1}
              onClick={() => shiftMonth(1)}
            >
              ›
            </button>
          </div>
        </div>
      </header>

      <main className="main">
        <div className="kpi-row">
          {kpis.map((k) => (
            <Kpi
              key={k.label}
              label={k.label}
              num={k.num}
              fmt={k.fmt}
              delta={k.delta}
              isRate={k.isRate}
              compare={state.compare}
              prevLabel={prevData ? monthShort(meta.months[monthIdx - 1]) : ''}
            />
          ))}
        </div>

        <div className="view" key={state.view + state.month}>
          {state.view === 'overview' && <OverviewView data={data} state={state} patch={patch} />}
          {state.view === 'categories' && <CategoriesView data={data} state={state} patch={patch} />}
          {state.view === 'recurring' && <RecurringView data={data} state={state} patch={patch} />}
          {state.view === 'transactions' && <TransactionsView data={data} state={state} patch={patch} />}
          {state.view === 'merchants' && <MerchantsView data={data} state={state} patch={patch} />}
          {state.view === 'tax' && <TaxView data={data} />}
          {state.view === 'goals' && <GoalsView data={data} state={state} />}
          {state.view === 'budgets' && <BudgetsView data={data} state={state} />}
        </div>

        <div className="generator">
          Ledger v{__APP_VERSION__} · statements {meta.data_start} to {meta.data_end} · <kbd>←</kbd> <kbd>→</kbd> change month
        </div>
      </main>
    </div>
  )
}

function Kpi({
  label,
  num,
  fmt,
  delta,
  isRate,
  compare,
  prevLabel,
}: {
  label: string
  num: number | null
  fmt: (v: number | null) => string
  delta: number | null
  isRate?: boolean
  compare: boolean
  prevLabel: string
}) {
  const animated = useCountUp(num ?? 0)
  const showDelta = compare && delta !== null
  const d = delta ?? 0
  const flat = Math.abs(d) < 0.5
  const goodDirection = label === 'Expenses' ? d < 0 : d > 0
  const tone = flat ? 'flat' : goodDirection ? 'good' : 'bad'
  const arrow = flat ? '' : d > 0 ? '▲ ' : '▼ '
  const text = isRate
    ? `${arrow}${Math.abs(d).toFixed(1)} pts`
    : `${arrow}${eurDelta(d).replace(/^[+−]/, '')}`
  return (
    <div className="kpi">
      <span className="label">{label}</span>
      <div className="kpi-value">{fmt(num === null ? null : animated)}</div>
      <div className="kpi-delta">
        {showDelta && (
          <>
            <span className={`delta ${tone}`}>{flat ? 'No change' : text}</span> vs {prevLabel}
          </>
        )}
      </div>
    </div>
  )
}
