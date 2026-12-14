/**
 * Typed API client + the dashboard payload contract (mirrors
 * crates/engine dashboard.rs — the exact shape of dashboard_data.json).
 */

export interface CategoryRow {
  name: string
  amount: number
  prev_amount: number
  delta_abs: number
  delta_pct: number | null
  amount_gross: number
  refund_offset: number
}

export interface TxRow {
  date: string
  description: string
  category: string
  product: string
  type: string
  amount: number
  fee: number
  is_exception: boolean
  exception_reason: string | null
  is_refund: boolean
  is_refunded: boolean
  matched_pair_date: string | null
}

export interface SubRow {
  merchant: string
  merchant_key: string
  category: string
  cadence: string
  amount: number
  typical_amount: number
  flagged_new: boolean
  flagged_price_change: boolean
  reasons: string[]
}

export interface MonthException {
  date: string
  description: string
  amount: number
  category: string
  reason: string
}

export interface TypicalMonth {
  expenses: number
  net: number
  savings_rate: number | null
  categories: CategoryRow[]
  one_off_total: number
  recurring_share_pct: number
  one_off_share_pct: number
}

export interface MonthData {
  income: number
  expenses: number
  net: number
  savings_rate: number | null
  transaction_count: number
  categories: CategoryRow[]
  transactions: TxRow[]
  balances_month_end: Record<string, number>
  recurring_total: number
  one_off_total: number
  recurring_share_pct: number
  one_off_share_pct: number
  subscriptions: SubRow[]
  rent_gross: number
  rent_offset: number
  rent_net: number
  exceptions: MonthException[]
  expenses_gross: number
  refund_offset: number
  typical: TypicalMonth
}

export interface TrajectoryPoint {
  month: string
  income: number
  expenses: number
  net: number
  savings_rate: number | null
  expenses_typical: number
  net_typical: number
  savings_rate_typical: number | null
}

export interface RecurringMerchant {
  merchant: string
  merchant_key: string
  category: string
  cadence: string
  cadence_median_days: number
  typical_amount: number
  mean_amount: number
  latest_amount: number
  occurrence_count: number
  distinct_months: number
  first_seen: string
  last_seen: string
  months_active: string[]
  flagged: boolean
  reasons: string[]
}

export interface TaxRelief {
  id: string
  name: string
  value_summary: string
  estimated_value_eur: number | null
  your_situation: string
  how_to_claim: string
  deadline: string
  notes: string[]
  source: { label: string; url: string }
  verified: boolean
  verified_on: string
}

export interface InsightMonth {
  headline: string
  bullets: string[]
}

export interface DashboardPayload {
  meta: {
    generated_at: string
    data_start: string
    data_end: string
    months: string[]
    currency: string
    product_display_names: Record<string, string>
    initial_month?: string
  }
  overall: {
    total_income: number
    total_expense: number
    net: number
    current_balance: Record<string, number>
    total_balance: number
    trajectory: TrajectoryPoint[]
  }
  months: Record<string, MonthData>
  recurring: RecurringMerchant[]
  insights: { generated_at: string; months: Record<string, InsightMonth> }
  tax_reliefs: TaxRelief[]
  goals?: Goals
  budgets?: Record<string, BudgetStatus[]>
  profile?: ProfileInfo
}

export interface Goals {
  emergency_fund_balance: number
  emergency_fund_target: number
  emergency_fund_months: number
  emergency_fund_progress_pct: number
  median_monthly_income: number
  savings_rate_target_pct: number
  trailing_savings_rate: number | null
  runway_months: number
  sinking_funds: { name: string; month: string; estimate_eur: number; in_range: boolean }[]
  as_of: string
}

export interface BudgetStatus {
  category: string
  target: number
  actual: number
  delta: number
  usage_pct: number | null
}

export interface ProfileInfo {
  emergency_fund_months: number
  savings_rate_target_pct: number
  sinking_funds: { name: string; month: string; estimate_eur: number }[]
  budgets: [string, number][]
  tax_year: number
  employments: { employer: string; from: string; to: string | null }[]
}
export async function fetchDashboard(): Promise<DashboardPayload> {
  const res = await fetch('/api/dashboard')
  if (!res.ok) throw new Error(`API ${res.status}`)
  return res.json() as Promise<DashboardPayload>
}

export interface Health {
  status: string
  version: string
}

/** "2026-03" → "Mar 2026" */
export function monthLabel(mk: string): string {
  const names = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec']
  const [y, m] = mk.split('-')
  return `${names[Number(m) - 1] ?? mk} ${y}`
}

/** "2026-03" → "Mar" */
export function monthShort(mk: string): string {
  return monthLabel(mk).split(' ')[0]
}

const eurFmt = new Intl.NumberFormat('en-IE', {
  maximumFractionDigits: 0,
})
const eurFmt2 = new Intl.NumberFormat('en-IE', {
  minimumFractionDigits: 2,
  maximumFractionDigits: 2,
})

/** €1,234 — compact, tabular-friendly; normalises −0 → 0 */
export function eur(v: number): string {
  const r = Math.round(v) || 0
  return `${r < 0 ? '−' : ''}€${eurFmt.format(Math.abs(r))}`
}

/** Signed change: "+€1,234" / "−€56" / "€0" */
export function eurDelta(v: number): string {
  const r = Math.round(v) || 0
  return `${r > 0 ? '+' : r < 0 ? '−' : ''}€${eurFmt.format(Math.abs(r))}`
}

/** €1,234.56 — exact cents */
export function eur2(v: number): string {
  return `${v < 0 ? '−' : ''}€${eurFmt2.format(Math.abs(v))}`
}

/** Signed percent with 1 decimal: "+12.3%" / "−4.0%" / "—" */
export function pct(v: number | null): string {
  if (v === null || Number.isNaN(v)) return '—'
  const sign = v > 0 ? '+' : v < 0 ? '−' : ''
  return `${sign}${Math.abs(v).toFixed(1)}%`
}

/** Savings rate as "53%" / "−323%" / "—" */
export function rate(v: number | null): string {
  if (v === null) return '—'
  const sign = v < 0 ? '−' : ''
  return `${sign}${Math.abs(Math.round(v))}%`
}
