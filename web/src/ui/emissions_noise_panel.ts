export interface EmissionsAndCorridorPayload {
  scenario_id: string;
  policy_label: string;
  total_fuel_burn_kg: number;
  total_co2_tonnes: number;
  total_nox_kg: number;
  mean_co2_per_movement_kg: number;
  wake_bands: Array<{
    wake_code: string;
    operations_count: number;
    taxi_fuel_kg: number;
    airborne_hold_fuel_kg: number;
    deice_apu_fuel_kg: number;
    total_co2_kg: number;
    total_nox_kg: number;
  }>;
  noise_corridors: Array<{
    corridor_id: string;
    community_name: string;
    overflight_events: number;
    super_or_heavy_overflights: number;
    quiet_hours_events: number;
    population_weighted_exposure: number;
  }>;
}

function escapeText(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

/**
 * Renders detailed ICAO LTO emission inventory (Fuel, CO2, NOx by Wake Category)
 * and the 8-corridor Community Noise Exposure & 15:00 Respite scorecard.
 */
export function renderEmissionsAndNoisePanel(
  container: HTMLElement,
  payload: EmissionsAndCorridorPayload | null,
): void {
  if (!payload) {
    container.innerHTML = `<p class="muted">Click "Load Studio Deep Analytics" to inspect ICAO LTO CO2/NOx &amp; community noise corridors.</p>`;
    return;
  }

  const wakeRows = payload.wake_bands
    .map(
      (b) => `
      <tr>
        <td><code>${escapeText(b.wake_code)}</code></td>
        <td>${b.operations_count}</td>
        <td>${b.taxi_fuel_kg.toFixed(0)} kg</td>
        <td>${b.airborne_hold_fuel_kg.toFixed(0)} kg</td>
        <td>${b.deice_apu_fuel_kg.toFixed(0)} kg</td>
        <td><b>${(b.total_co2_kg / 1000).toFixed(2)} t</b></td>
        <td>${b.total_nox_kg.toFixed(1)} kg</td>
      </tr>`,
    )
    .join("");

  const corrRows = payload.noise_corridors
    .map(
      (c) => `
      <tr>
        <td><strong>${escapeText(c.community_name)}</strong></td>
        <td>${c.overflight_events}</td>
        <td>${c.super_or_heavy_overflights}</td>
        <td>${c.quiet_hours_events}</td>
        <td>${c.population_weighted_exposure.toLocaleString()}</td>
      </tr>`,
    )
    .join("");

  container.innerHTML = `
    <div class="kpi-mini-row">
      <div><span class="k">Total LTO Fuel</span><strong>${(payload.total_fuel_burn_kg / 1000).toFixed(1)} t</strong></div>
      <div><span class="k">Total LTO CO2</span><strong>${payload.total_co2_tonnes.toFixed(1)} t</strong></div>
      <div><span class="k">Total NOx</span><strong>${payload.total_nox_kg.toFixed(1)} kg</strong></div>
      <div><span class="k">Mean CO2 / Op</span><strong>${payload.mean_co2_per_movement_kg.toFixed(0)} kg</strong></div>
    </div>

    <div class="ops-grid">
      <div>
        <h3>ICAO LTO Fuel, CO2 &amp; NOx by Wake Category</h3>
        <table>
          <thead><tr><th>Wake</th><th>Ops</th><th>Taxi Fuel</th><th>Air Hold</th><th>De-Ice APU</th><th>CO2</th><th>NOx</th></tr></thead>
          <tbody>${wakeRows}</tbody>
        </table>
      </div>
      <div>
        <h3>Community Noise Corridor Overflights</h3>
        <table>
          <thead><tr><th>Corridor</th><th>Overflights</th><th>Heavy/Super</th><th>Night (23:30-06:00)</th><th>Pop Index</th></tr></thead>
          <tbody>${corrRows}</tbody>
        </table>
      </div>
    </div>
  `;
}
