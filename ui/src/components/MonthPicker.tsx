import { useEffect, useMemo, useRef, useState } from 'react'

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']

/**
 * Dropdown month picker — year sections with a 12-cell month grid.
 * Replaces the month-chip row, which piled up as statements grew.
 * Value format `YYYY-MM`, unchanged, so hash deep-links still work.
 */
export function MonthPicker({ months, value, onPick }: { months: string[]; value: string; onPick: (m: string) => void }) {
  const [open, setOpen] = useState(false)
  const root = useRef<HTMLDivElement>(null)

  const byYear = useMemo(() => {
    const map = new Map<string, Set<number>>()
    for (const m of months) {
      const [y, mo] = m.split('-')
      if (!map.has(y)) map.set(y, new Set())
      map.get(y)!.add(Number(mo))
    }
    // Newest year first, months in calendar order.
    return [...map.entries()].sort((a, b) => Number(b[0]) - Number(a[0])) as [string, Set<number>][]
  }, [months])

  useEffect(() => {
    if (!open) return
    const onDoc = (e: MouseEvent) => {
      if (root.current && !root.current.contains(e.target as Node)) setOpen(false)
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') setOpen(false)
    }
    document.addEventListener('mousedown', onDoc)
    document.addEventListener('keydown', onKey)
    return () => {
      document.removeEventListener('mousedown', onDoc)
      document.removeEventListener('keydown', onKey)
    }
  }, [open])

  const [year, mon] = value.split('-')
  const label = `${MONTHS[Number(mon) - 1] ?? mon} ${year}`

  return (
    <div className="month-picker" ref={root}>
      <button
        className="month-btn"
        aria-haspopup="listbox"
        aria-expanded={open}
        onClick={() => setOpen((o) => !o)}
      >
        <span className="month-btn-label">{label}</span>
        <span className="caret" aria-hidden>
          ▾
        </span>
      </button>
      {open && (
        <div className="month-panel" role="listbox" aria-label="Statement month">
          {byYear.map(([y, set]) => (
            <div key={y} className="month-year">
              <div className="micro month-year-label">{y}</div>
              <div className="month-grid">
                {MONTHS.map((name, i) => {
                  const m = `${y}-${String(i + 1).padStart(2, '0')}`
                  const have = set.has(i + 1)
                  return (
                    <button
                      key={m}
                      role="option"
                      aria-selected={m === value}
                      disabled={!have}
                      className={`month-cell${m === value ? ' active' : ''}`}
                      onClick={() => {
                        onPick(m)
                        setOpen(false)
                      }}
                    >
                      {name}
                    </button>
                  )
                })}
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  )
}
