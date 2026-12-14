/**
 * Tax — Irish relief cards from the engine's verified content
 * (`tax_reliefs.json`, verified 2026-08-07). Figures are content, not
 * computed; re-verify against revenue.ie before acting on them.
 * Each card leads with what it's worth; the situation, how to claim,
 * deadline and notes open on demand.
 */

import type { DashboardPayload } from '../../lib/api'
import { eur } from '../../lib/api'

export function TaxView({ data }: { data: DashboardPayload }) {
  const year = data.profile?.tax_year
  const employments = data.profile?.employments ?? []

  return (
    <div>
      {year !== undefined && employments.length > 0 && (
        <section className="card tax-timeline">
          <div className="card-head">
            <h2 className="card-title">Tax year {year}</h2>
            <span className="card-sub">employments from profile.yaml</span>
          </div>
          <div className="timeline">
            {employments.map((e) => (
              <div key={e.employer} className="timeline-row">
                <span className="timeline-dot" aria-hidden />
                <span className="timeline-employer">{e.employer}</span>
                <span className="mono timeline-period">
                  {e.from} → {e.to ?? 'present'}
                </span>
              </div>
            ))}
          </div>
          <details className="explainer">
            <summary>Why this matters</summary>
            <p>
              Two PAYE employments in one year: watch the first payslip from the new employer for emergency tax
              (RPN transfer). Details are in the card below. Relief figures are the engine’s verified
              cards; nothing on this page is computed from rates.
            </p>
          </details>
        </section>
      )}

      <div className="card-head" style={{ padding: '0 4px' }}>
        <h2 className="card-title">Reliefs and checks</h2>
        <span className="card-sub">
          {data.tax_reliefs.length} cards · verified against revenue.ie
        </span>
      </div>

      <div className="tax-grid">
        {data.tax_reliefs.map((r) => (
          <section key={r.id} className="card tax-card">
            <div className="tax-head">
              <h3 className="card-title">{r.name}</h3>
              <span className={`pill ${r.verified ? 'good' : 'warn'}`}>{r.verified ? 'Verified' : 'Unverified'}</span>
            </div>
            {r.estimated_value_eur !== null && (
              <div className="tax-value mono">
                ≈ {eur(r.estimated_value_eur)}
                <span className="per">per year</span>
              </div>
            )}
            <p className="tax-summary">{r.value_summary}</p>
            <div className="tax-source">
              <a href={r.source.url} target="_blank" rel="noreferrer">
                {r.source.label}
              </a>{' '}
              · checked {r.verified_on}
            </div>
            <details className="tax-details">
              <summary>
                How to claim and deadline <span className="chev" aria-hidden>▾</span>
              </summary>
              <dl className="tax-dl">
                <div>
                  <dt>Your situation</dt>
                  <dd>{r.your_situation}</dd>
                </div>
                <div>
                  <dt>How to claim</dt>
                  <dd>{r.how_to_claim}</dd>
                </div>
                <div>
                  <dt>Deadline</dt>
                  <dd>{r.deadline}</dd>
                </div>
              </dl>
              {r.notes.length > 0 && (
                <ul className="tax-notes">
                  {r.notes.map((n, i) => (
                    <li key={i}>{n}</li>
                  ))}
                </ul>
              )}
            </details>
          </section>
        ))}
      </div>
    </div>
  )
}
