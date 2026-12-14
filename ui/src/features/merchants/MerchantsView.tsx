/**
 * Merchants — preset chips + live autocomplete over every merchant in the
 * statement, stats row, per-month trend tiles, and the selection's
 * transactions for the active month.
 */

import { useMemo, useState } from 'react'
import type { DashboardPayload, TxRow } from '../../lib/api'
import { eur, eur2, monthLabel } from '../../lib/api'
import { MonthBars } from '../../charts/MonthBars'
import { Tooltip, useTooltip } from '../../components/Tooltip'
import type { AppState } from '../../state/useAppState'

interface Props {
  data: DashboardPayload
  state: AppState
  patch: (p: Partial<AppState>) => void
}

const PRESETS: { label: string; includes: string[] }[] = [
  { label: 'Dining delivery', includes: ['deliveroo', 'swiggy', 'domino', 'pizza', 'hadi foods', 'hyderabadi'] },
  { label: 'Pubs', includes: ['pub', "o'regan", 'whelan', 'mackenzie', 'george', 'kehoes', 'mayson', 'bleeding horse'] },
  { label: 'Groceries', includes: ['tesco', 'spar', 'dunnes', 'lidl', 'aldi'] },
]

interface MerchantStat {
  desc: string
  count: number
  total: number
}

export function MerchantsView({ data, state, patch }: Props) {
  const [selected, setSelected] = useState<string[]>([])
  const [query, setQuery] = useState('')
  const [showSuggest, setShowSuggest] = useState(false)
  const { tip, show, hide } = useTooltip()

  // Merchant universe across the whole statement (cash-flow rows).
  const merchants = useMemo(() => {
    const map = new Map<string, MerchantStat>()
    for (const m of Object.values(data.months)) {
      for (const t of m.transactions) {
        const e = map.get(t.description) ?? { desc: t.description, count: 0, total: 0 }
        e.count += 1
        e.total += Math.abs(t.amount)
        map.set(t.description, e)
      }
    }
    return [...map.values()].sort((a, b) => b.total - a.total)
  }, [data])

  const suggestions = useMemo(() => {
    if (!query.trim()) return []
    const q = query.toLowerCase()
    return merchants.filter((m) => m.desc.toLowerCase().includes(q)).slice(0, 12)
  }, [query, merchants])

  // Selected merchants' rows, per month.
  const selectedRowsByMonth = useMemo(() => {
    const sel = new Set(selected)
    const out = new Map<string, TxRow[]>()
    for (const [mk, m] of Object.entries(data.months)) {
      const rows = m.transactions.filter((t) => sel.has(t.description))
      if (rows.length) out.set(mk, rows)
    }
    return out
  }, [selected, data])

  const allSelectedRows = useMemo(
    () => [...selectedRowsByMonth.values()].flat(),
    [selectedRowsByMonth],
  )
  const selTotal = allSelectedRows.reduce((s, t) => s + Math.abs(t.amount), 0)
  const selCount = allSelectedRows.length
  const dates = allSelectedRows.map((t) => t.date).sort()
  const monthTotals = data.meta.months.map((mk) =>
    (selectedRowsByMonth.get(mk) ?? []).reduce((s, t) => s + Math.abs(t.amount), 0),
  )
  const monthCounts = data.meta.months.map((mk) => (selectedRowsByMonth.get(mk) ?? []).length)

  const applyPreset = (includes: string[]) => {
    const match = merchants.filter((m) => includes.some((p) => m.desc.toLowerCase().includes(p)))
    setSelected(match.map((m) => m.desc))
  }

  return (
    <section className="card">
      <Tooltip tip={tip} />
      <div className="card-head">
        <h2 className="card-title">Merchant explorer</h2>
        <span className="card-sub">across the whole statement</span>
        <div className="card-head-end">
          <span className="label">Presets</span>
          <div className="chip-row">
            {PRESETS.map((p) => (
              <button key={p.label} className="chip" onClick={() => applyPreset(p.includes)}>
                {p.label}
              </button>
            ))}
          </div>
        </div>
      </div>

      <div className="merchant-search">
        <input
          className="input"
          placeholder="Search merchants to add them…"
          value={query}
          onChange={(e) => {
            setQuery(e.target.value)
            setShowSuggest(true)
          }}
          onFocus={() => setShowSuggest(true)}
          onBlur={() => setTimeout(() => setShowSuggest(false), 150)}
          aria-label="Search merchants"
        />
        {showSuggest && suggestions.length > 0 && (
          <div className="suggest-list">
            {suggestions.map((s) => (
              <button
                key={s.desc}
                className="suggest-row"
                onMouseDown={() => {
                  setSelected((sel) => (sel.includes(s.desc) ? sel : [...sel, s.desc]))
                  setQuery('')
                }}
              >
                <span>{s.desc}</span>
                <span className="mono suggest-meta">
                  {s.count}× · {eur(s.total)}
                </span>
              </button>
            ))}
          </div>
        )}
      </div>

      {selected.length > 0 && (
        <div className="filter-chips">
          {selected.map((s) => (
            <button
              key={s}
              className="chip filter-chip"
              onClick={() => setSelected((sel) => sel.filter((x) => x !== s))}
            >
              {s} <span className="x" aria-hidden>×</span>
            </button>
          ))}
          <button className="link-btn" onClick={() => setSelected([])} style={{ marginLeft: 6 }}>
            Clear all
          </button>
        </div>
      )}

      {selected.length === 0 ? (
        <p className="empty">Pick a preset or search for a merchant to see its totals and monthly trend.</p>
      ) : (
        <>
          <div className="merchant-stats">
            <div className="m-stat">
              <div className="label">Transactions</div>
              <div className="mono m-stat-value">{selCount}</div>
            </div>
            <div className="m-stat">
              <div className="label">Total spent</div>
              <div className="mono m-stat-value">{eur(selTotal)}</div>
            </div>
            <div className="m-stat">
              <div className="label">Average ticket</div>
              <div className="mono m-stat-value">{eur(selCount ? selTotal / selCount : 0)}</div>
            </div>
            <div className="m-stat">
              <div className="label">Date range</div>
              <div className="mono m-stat-value m-stat-date">
                {dates[0]} → {dates[dates.length - 1]}
              </div>
            </div>
          </div>

          <div className="section-label">Monthly spend</div>
          <MonthBars
            months={data.meta.months}
            series={[{ key: 'spend', color: 'var(--accent)', values: monthTotals }]}
            activeMonth={state.month}
            height={170}
            onJump={(m) => patch({ month: m })}
            onHover={show}
            onLeave={hide}
            tip={(i) => (
              <>
                <div className="tip-title">{monthLabel(data.meta.months[i])}</div>
                <div className="tip-row">
                  <span className="tip-key">{monthCounts[i]} transactions</span>
                  <b className="mono">{eur(monthTotals[i])}</b>
                </div>
              </>
            )}
          />

          <div className="section-label">In {monthLabel(state.month)}</div>
          <div className="tx-scroll">
            <table className="tx-table">
              <thead>
                <tr>
                  <th>Date</th>
                  <th>Description</th>
                  <th>Category</th>
                  <th className="right">Amount</th>
                </tr>
              </thead>
              <tbody>
                {(selectedRowsByMonth.get(state.month) ?? []).map((t, i) => (
                  <tr key={`${t.date}-${t.description}-${i}`}>
                    <td className="mono tx-date">{t.date}</td>
                    <td className="tx-desc">{t.description}</td>
                    <td className="tx-cat">{t.category}</td>
                    <td className={`mono tx-amount${t.amount < 0 ? ' out' : ' in'}`}>{eur2(t.amount)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
            {(selectedRowsByMonth.get(state.month) ?? []).length === 0 && (
              <p className="empty">Nothing for the selected merchants in {monthLabel(state.month)}.</p>
            )}
          </div>
        </>
      )}
    </section>
  )
}
