/**
 * App state with URL-hash sync — the deep-link contract from the old
 * dashboard: #month=2026-06&view=overview&compare=1&typical=0
 */

import { useCallback, useEffect, useState } from 'react'
import type { DashboardPayload } from '../lib/api'

export const VIEWS = ['overview', 'categories', 'recurring', 'transactions', 'merchants', 'tax', 'goals', 'budgets'] as const
export type ViewName = (typeof VIEWS)[number]

export interface AppState {
  view: ViewName
  month: string // "YYYY-MM"
  compare: boolean
  typical: boolean // exclude one-offs
  category: string // transactions drill filter ('' = all)
  account: string // transactions account filter ('' = all)
  search: string // transactions live search
  minAbs: number // transactions min |amount|
}

const DEFAULT_STATE: AppState = {
  view: 'overview',
  month: '',
  compare: true,
  typical: false,
  category: '',
  account: '',
  search: '',
  minAbs: 0,
}

function parseHash(hash: string): Partial<AppState> {
  const out: Partial<AppState> = {}
  if (!hash.startsWith('#')) return out
  for (const pair of hash.slice(1).split('&')) {
    const [k, v] = pair.split('=')
    if (!k || v === undefined) continue
    if (k === 'view' && (VIEWS as readonly string[]).includes(v)) out.view = v as ViewName
    if (k === 'month' && /^\d{4}-\d{2}$/.test(v)) out.month = v
    if (k === 'compare') out.compare = v === '1'
    if (k === 'typical') out.typical = v === '1'
    if (k === 'category') out.category = decodeURIComponent(v)
    if (k === 'account') out.account = decodeURIComponent(v)
    if (k === 'search') out.search = decodeURIComponent(v)
    if (k === 'min') out.minAbs = Number(v) || 0
  }
  return out
}

function toHash(s: AppState): string {
  const parts = [
    `month=${s.month}`,
    `view=${s.view}`,
    `compare=${s.compare ? 1 : 0}`,
    `typical=${s.typical ? 1 : 0}`,
  ]
  if (s.category) parts.push(`category=${encodeURIComponent(s.category)}`)
  if (s.account) parts.push(`account=${encodeURIComponent(s.account)}`)
  if (s.search) parts.push(`search=${encodeURIComponent(s.search)}`)
  if (s.minAbs > 0) parts.push(`min=${s.minAbs}`)
  return `#${parts.join('&')}`
}
/**
 * Owns view/month/toggle state, persists to location.hash, and handles
 * back/forward + keyboard (←/→ month switch). `data` seeds the initial
 * month from the payload (meta.initial_month > last month).
 */
export function useAppState(data: DashboardPayload | null) {
  const [state, setState] = useState<AppState>(() => {
    const fromHash = parseHash(window.location.hash)
    return { ...DEFAULT_STATE, ...fromHash }
  })

  // Sync state → hash. Assignment (not replaceState) so each change becomes
  // a history entry — back/forward walks month/view states, like the old
  // dashboard. The hashchange listener (below) re-derives the same state,
  // so self-originated echoes are no-ops.
  useEffect(() => {
    const target = toHash(state)
    if (window.location.hash !== target) {
      window.location.hash = target.slice(1)
    }
  }, [state])

  const months = data?.meta.months ?? []

  // Seed month once data arrives (unless the hash already pinned one that
  // exists in the data).
  useEffect(() => {
    if (months.length === 0) return
    setState((s) => {
      if (s.month && months.includes(s.month)) return s
      const initial =
        data?.meta.initial_month && months.includes(data.meta.initial_month)
          ? data.meta.initial_month
          : months[months.length - 1]
      return { ...s, month: initial }
    })
    // Re-run only when the month set changes (watch mode may extend it).
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [months.join(',')])

  // Sync hash → state (back/forward, manual edits).
  useEffect(() => {
    const onHashChange = () => {
      setState((s) => ({ ...s, ...parseHash(window.location.hash) }))
    }
    window.addEventListener('hashchange', onHashChange)
    return () => window.removeEventListener('hashchange', onHashChange)
  }, [])


  // Keyboard: ← / → move month.
  const shiftMonth = useCallback(
    (delta: number) => {
      setState((s) => {
        const idx = months.indexOf(s.month)
        if (idx === -1) return s
        const next = months[idx + delta]
        return next ? { ...s, month: next } : s
      })
    },
    [months],
  )

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement
      if (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable)
        return
      if (e.key === 'ArrowLeft') shiftMonth(-1)
      if (e.key === 'ArrowRight') shiftMonth(1)
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [shiftMonth])

  const patch = useCallback((p: Partial<AppState>) => setState((s) => ({ ...s, ...p })), [])

  return { state, patch, shiftMonth }
}
