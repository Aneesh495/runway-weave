export interface RulesPresetsAndHistoryPayload {
  presets: Array<[
    {
      preset: string;
      title: string;
      flow_direction: string;
      allows_dual_runway_alternation: boolean;
      parallel_independent: boolean;
      stagger_buffer_secs: number;
      max_sustained_arrivals_per_hour: number;
      max_sustained_departures_per_hour: number;
    },
    number,
  ]>;
  annual_benchmarks: Array<{
    year: number;
    total_passengers: number;
    commercial_atms: number;
    all_atms_including_positioning: number;
    avg_pax_per_atm: number;
    westerly_split_pct: number;
    easterly_split_pct: number;
    dep_15m_punctuality_pct: number;
    source_note: string;
  }>;
  regional_atm_total_pct: number;
  regional_pax_total_pct: number;
  regional_mix: Array<{
    market_id: string;
    region_name: string;
    atm_share_pct: number;
    passenger_share_pct: number;
    representative_stations: string[];
    typical_bank_window_utc: string;
  }>;
  caa_2025_all_atms: number;
}

function escapeText(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

/**
 * Renders the Provenance Registry, Operational Ruleset Presets (with theoretical throughput curves),
 * UK CAA / Heathrow 2019-2025 historical aggregate tables, and Regional Market Shares.
 */
export function renderDataSourcesAndRulesPanel(
  container: HTMLElement,
  payload: RulesPresetsAndHistoryPayload | null,
  sources: Array<{ source_id: string; title: string; url: string }>,
): void {
  if (!payload) {
    container.innerHTML = `<p class="muted">Loading operational rules presets &amp; public UK CAA reference data...</p>`;
    return;
  }

  const presetRows = payload.presets
    .map(
      ([rb, cap]) => `
      <tr>
        <td><strong>${escapeText(rb.title)}</strong><div class="muted small"><code>${escapeText(rb.preset)}</code></div></td>
        <td>${escapeText(rb.flow_direction)}</td>
        <td>${rb.allows_dual_runway_alternation ? "Dual Alternating" : rb.parallel_independent ? "Dual Indep" : `Staggered (${rb.stagger_buffer_secs}s)`}</td>
        <td>${rb.max_sustained_arrivals_per_hour} arr / ${rb.max_sustained_departures_per_hour} dep</td>
        <td><b>${cap.toFixed(1)} ops/hr</b></td>
      </tr>`,
    )
    .join("");

  const histRows = payload.annual_benchmarks
    .map(
      (b) => `
      <tr>
        <td><strong>${b.year}</strong></td>
        <td>${(b.total_passengers / 1_000_000).toFixed(2)}M</td>
        <td>${b.all_atms_including_positioning.toLocaleString()}</td>
        <td>${b.avg_pax_per_atm.toFixed(1)}</td>
        <td>${b.westerly_split_pct.toFixed(1)}% / ${b.easterly_split_pct.toFixed(1)}%</td>
        <td>${b.dep_15m_punctuality_pct.toFixed(1)}%</td>
      </tr>`,
    )
    .join("");

  const mixRows = payload.regional_mix
    .map(
      (m) => `
      <tr>
        <td><strong>${escapeText(m.region_name)}</strong></td>
        <td>${m.atm_share_pct.toFixed(1)}%</td>
        <td>${m.passenger_share_pct.toFixed(1)}%</td>
        <td><code>${escapeText(m.representative_stations.slice(0, 6).join(", "))}</code></td>
        <td class="muted small">${escapeText(m.typical_bank_window_utc)}</td>
      </tr>`,
    )
    .join("");

  const srcList = sources
    .map(
      (s) =>
        `<li><code>${escapeText(s.source_id)}</code>: ${escapeText(s.title)} (<span class="muted">${escapeText(s.url)}</span>)</li>`,
    )
    .join("");

  container.innerHTML = `
    <div class="callout-info">
      <strong>Explicit Provenance Policy:</strong> Published Heathrow rules (15:00 westerly alternation, 23:30-06:00 night quota, easterly non-alternation) and UK CAA 2019-2025 traffic aggregates (2025 peak: <b>${payload.caa_2025_all_atms.toLocaleString()}</b> ATMs) carry <code>PublishedRuleParameter</code> / <code>PublicAggregateSynthetic</code> tags. Individual flight schedules are calibrated synthetic demand banks rather than proprietary airline ACL filings.
    </div>

    <div class="ops-grid">
      <div>
        <h3>Operational Ruleset Presets &amp; Capacity Envelopes</h3>
        <table>
          <thead><tr><th>Ruleset</th><th>Flow</th><th>Parallel Policy</th><th>Caps</th><th>50/50 Throughput</th></tr></thead>
          <tbody>${presetRows}</tbody>
        </table>
      </div>
      <div>
        <h3>UK CAA / Heathrow Historical Benchmarks (2019-2025)</h3>
        <table>
          <thead><tr><th>Year</th><th>Pax</th><th>All ATMs</th><th>Pax/ATM</th><th>W / E Split</th><th>Dep OTP15</th></tr></thead>
          <tbody>${histRows}</tbody>
        </table>
      </div>
    </div>

    <h3>Hub Market Mix (${payload.regional_atm_total_pct.toFixed(0)}% ATMs / ${payload.regional_pax_total_pct.toFixed(0)}% Pax) &amp; Primary Registry</h3>
    <table>
      <thead><tr><th>Market</th><th>ATM Share</th><th>Pax Share</th><th>Core Stations</th><th>Bank Windows</th></tr></thead>
      <tbody>${mixRows}</tbody>
    </table>
    <ul class="source-list">${srcList}</ul>
  `;
}
