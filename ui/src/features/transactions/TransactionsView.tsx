/**
 * Transactions — the full month table: live search, min-€, account chips,
 * sortable headers, removable filter chips, badges, CSV export.
 */

import { useEffect, useMemo, useRef, useState } from 'react'
import type { DashboardPayload, TxRow } from '../../lib/api'
import { eur2, monthLabel } from '../../lib/api'
import type { AppState } from '../../state/useAppState'

interface Props {
  data: DashboardPayload
  state: AppState
  patch: (p: Partial<AppState>) => void
}

type SortKey = 'date' | 'description' | 'category' | 'amount'
type SortDir = 'asc' | 'desc'

function csvEscape(v: string): string {
  return /[",\n]/.test(v) ? `"${v.replaceAll('"', '""')}"` : v
}

export function TransactionsView({ data, state, patch }: Props) {
  const [sortKey, setSortKey] = useState<SortKey>('amount')
  const [sortDir, setSortDir] = useState<SortDir>('desc')
  const searchRef = useRef<HTMLInputElement>(null)
  const monthData = data.months[state.month]

  // `/` focuses search.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const t = e.target as HTMLElement
      if (e.key === '/' && t.tagName !== 'INPUT') {
        e.preventDefault()
        searchRef.current?.focus()
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [])

  const products = useMemo(
    () => Object.keys(data.meta.product_display_names),
    [data.meta.product_display_names],
  )

  const rows = useMemo(() => {
    const q = state.search.toLowerCase()
    let out = monthData.transactions.filter(
      (t) =>
        (!state.category || t.category === state.category) &&
        (!state.account || t.product === state.account) &&
        (!q || t.description.toLowerCase().includes(q)) &&
        Math.abs(t.amount) >= state.minAbs,
    )
    const dir = sortDir === 'asc' ? 1 : -1
    out = [...out].sort((a, b) => {
      switch (sortKey) {
        case 'date':
          return dir * a.date.localeCompare(b.date)
        case 'description':
          return dir * a.description.localeCompare(b.description)
        case 'category':
          return dir * a.category.localeCompare(b.category)
        default:
          return dir * (a.amount - b.amount)
      }
    })
    return out
  }, [monthData.transactions, state.category, state.account, state.search, state.minAbs, sortKey, sortDir])

  const toggleSort = (key: SortKey) => {
    if (sortKey === key) {
      setSortDir((d) => (d === 'asc' ? 'desc' : 'asc'))
    } else {
      setSortKey(key)
      setSortDir(key === 'amount' ? 'desc' : 'asc')
    }
  }

  const exportCsv = () => {
    const header = 'Date,Description,Category,Account,Type,Amount,Fee'
    const lines = rows.map((t) =>
      [
        t.date,
        csvEscape(t.description),
        csvEscape(t.category),
        csvEscape(data.meta.product_display_names[t.product] ?? t.product),
        csvEscape(t.type),
        t.amount.toFixed(2),
        t.fee.toFixed(2),
      ].join(','),
    )
    const blob = new Blob([[header, ...lines].join('\n')], { type: 'text/csv' })
    const a = document.createElement('a')
    a.href = URL.createObjectURL(blob)
    a.download = `ledger-${state.month}${state.category ? `-${state.category.toLowerCase().replace(/[^a-z0-9]+/g, '-')}` : ''}.csv`
    a.click()
    URL.revokeObjectURL(a.href)
  }

  const activeFilters: { label: string; clear: () => void }[] = []
  if (state.category) activeFilters.push({ label: `Category: ${state.category}`, clear: () => patch({ category: '' }) })
  if (state.account)
    activeFilters.push({ label: `Account: ${data.meta.product_display_names[state.account] ?? state.account}`, clear: () => patch({ account: '' }) })
  if (state.search) activeFilters.push({ label: `Search: ${state.search}`, clear: () => patch({ search: '' }) })
  if (state.minAbs > 0) activeFilters.push({ label: `Min €${state.minAbs}`, clear: () => patch({ minAbs: 0 }) })

  const header = (key: SortKey, label: string, right = false) => (
    <th className={right ? 'right' : undefined}>
      <button className={`th-sort${sortKey === key ? ' on' : ''}`} onClick={() => toggleSort(key)}>
        {label}
        {sortKey === key && <span aria-hidden>{sortDir === 'asc' ? ' ↑' : ' ↓'}</span>}
      </button>
    </th>
  )

  return (
    <section className="card">
      <div className="card-head">
        <h2 className="card-title">Transactions</h2>
        <span className="card-sub">
          {monthLabel(state.month)} · {rows.length === monthData.transactions.length ? `${rows.length} transactions` : `${rows.length} of ${monthData.transactions.length} transactions`}
        </span>
        <div className="card-head-end">
          <button className="btn" onClick={exportCsv}>
            Export CSV
          </button>
        </div>
      </div>
      <div className="tx-controls">
        <input
          ref={searchRef}
          className="input tx-search"
          placeholder="Search descriptions   /"
          value={state.search}
          onChange={(e) => patch({ search: e.target.value })}
          aria-label="Search transactions"
        />
        <input
          className="input tx-min"
          type="number"
          min={0}
          placeholder="Min €"
          value={state.minAbs || ''}
          onChange={(e) => patch({ minAbs: Number(e.target.value) || 0 })}
          aria-label="Minimum absolute amount"
        />
        <div className="seg" role="group" aria-label="Account filter">
          <button className={`chip${state.account === '' ? ' active' : ''}`} onClick={() => patch({ account: '' })}>
            All
          </button>
          {products.map((p) => (
            <button
              key={p}
              className={`chip${state.account === p ? ' active' : ''}`}
              onClick={() => patch({ account: state.account === p ? '' : p })}
            >
              {data.meta.product_display_names[p]}
            </button>
          ))}
        </div>
      </div>

      {activeFilters.length > 0 && (
        <div className="filter-chips">
          {activeFilters.map((f) => (
            <button key={f.label} className="chip filter-chip" onClick={f.clear}>
              {f.label} <span className="x" aria-hidden>×</span>
            </button>
          ))}
        </div>
      )}

      <div className="tx-scroll">
        <table className="tx-table">
          <thead>
            <tr>
              {header('date', 'Date')}
              <th>Description</th>
              {header('category', 'Category')}
              <th>Account</th>
              {header('amount', 'Amount', true)}
            </tr>
          </thead>
          <tbody>
            {rows.map((t, i) => (
              <TxLine key={`${t.date}-${t.description}-${i}`} t={t} names={data.meta.product_display_names} />
            ))}
          </tbody>
        </table>
        {rows.length === 0 && <p className="empty">No transactions match the filters.</p>}
      </div>
    </section>
  )
}

function TxLine({ t, names }: { t: TxRow; names: Record<string, string> }) {
  return (
    <tr>
      <td className="mono tx-date">{t.date}</td>
      <td className="tx-desc">
        {t.description}
        {(t.is_exception || t.is_refund || t.is_refunded || t.fee > 0) && (
          <span className="tx-badges">
            {t.is_exception && <span className="pill warn">{t.exception_reason}</span>}
            {t.is_refund && <span className="pill good">refund{t.matched_pair_date ? ` · ${t.matched_pair_date}` : ''}</span>}
            {t.is_refunded && <span className="pill good">refunded{t.matched_pair_date ? ` · ${t.matched_pair_date}` : ''}</span>}
            {t.fee > 0 && <span className="pill">fee {eur2(t.fee)}</span>}
          </span>
        )}
      </td>
      <td className="tx-cat">{t.category}</td>
      <td className="tx-cat">{names[t.product] ?? t.product}</td>
      <td className={`mono tx-amount${t.amount < 0 ? ' out' : ' in'}`}>{eur2(t.amount)}</td>
    </tr>
  )
}
