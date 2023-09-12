import type { PhysicalRunway, ScenarioBundle } from "../types.js";

export interface WizardDraftFlight {
  flight_id: string;
  callsign: string;
  carrier_code: string;
  kind: "arrival" | "departure";
  wake: "SuperHeavy" | "UpperHeavy" | "LowerHeavy" | "UpperMedium" | "LowerMedium" | "Light";
  terminal: "T2" | "T3" | "T4" | "T5A" | "T5B" | "T5C" | "Remote";
  station: string;
  minute_of_day: number;
  pax: number;
  lifeline: boolean;
}

export interface WizardCallbacks {
  onApplyToEditor: (bundle: ScenarioBundle) => void;
  onRunRehearsal: (bundle: ScenarioBundle) => Promise<void>;
}

const DEFAULT_DRAFT_FLIGHTS: WizardDraftFlight[] = [
  {
    flight_id: "WIZ-ARR-101",
    callsign: "BAW118",
    carrier_code: "BAW",
    kind: "arrival",
    wake: "UpperHeavy",
    terminal: "T5B",
    station: "JFK",
    minute_of_day: 510,
    pax: 295,
    lifeline: false,
  },
  {
    flight_id: "WIZ-ARR-102",
    callsign: "SIA306",
    carrier_code: "SIA",
    kind: "arrival",
    wake: "SuperHeavy",
    terminal: "T2",
    station: "SIN",
    minute_of_day: 514,
    pax: 430,
    lifeline: false,
  },
  {
    flight_id: "WIZ-DEP-201",
    callsign: "BAW1438",
    carrier_code: "BAW",
    kind: "departure",
    wake: "UpperMedium",
    terminal: "T5A",
    station: "EDI",
    minute_of_day: 590,
    pax: 172,
    lifeline: true,
  },
  {
    flight_id: "WIZ-DEP-202",
    callsign: "DLH903",
    carrier_code: "DLH",
    kind: "departure",
    wake: "UpperMedium",
    terminal: "T2",
    station: "FRA",
    minute_of_day: 602,
    pax: 184,
    lifeline: false,
  },
];

function escapeText(s: string): string {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}

function fmtMinute(m: number): string {
  const hr = Math.floor(m / 60) % 24;
  const mn = m % 60;
  return `${String(hr).padStart(2, "0")}:${String(mn).padStart(2, "0")}`;
}

/**
 * Interactive visual Scenario Composer Wizard built atop an active ScenarioBundle template:
 * lets operators append custom flight pairs, connecting banks, or runway closure events and
 * push directly into the schema validator + rehearsal engine.
 */
export function mountScenarioAuthorWizard(
  container: HTMLElement,
  getBaseScenario: () => ScenarioBundle | null,
  callbacks: WizardCallbacks,
): void {
  const draftFlights: WizardDraftFlight[] = [...DEFAULT_DRAFT_FLIGHTS];
  let closureRunway: PhysicalRunway = "South";
  let closureStartMin = 520;
  let closureDurationMin = 35;

  function render(): void {
    const rows = draftFlights
      .map(
        (f, i) => `
        <tr>
          <td><code>${escapeText(f.callsign)}</code></td>
          <td>${f.kind}</td>
          <td>${f.wake}</td>
          <td>${f.terminal}</td>
          <td>${f.station}</td>
          <td>${fmtMinute(f.minute_of_day)}</td>
          <td>${f.pax} pax ${f.lifeline ? "<span class='pill pill-ok'>LIFELINE</span>" : ""}</td>
          <td><button class="btn" data-remove-idx="${i}">Remove</button></td>
        </tr>`,
      )
      .join("");

    container.innerHTML = `
      <div class="wizard-form-grid">
        <label>Callsign <input id="wiz-callsign" value="VIR004" /></label>
        <label>Carrier <input id="wiz-carrier" value="VIR" /></label>
        <label>Movement
          <select id="wiz-kind"><option value="arrival">Arrival</option><option value="departure">Departure</option></select>
        </label>
        <label>Wake
          <select id="wiz-wake">
            <option value="UpperHeavy">UpperHeavy</option>
            <option value="SuperHeavy">SuperHeavy</option>
            <option value="LowerHeavy">LowerHeavy</option>
            <option value="UpperMedium" selected>UpperMedium</option>
            <option value="LowerMedium">LowerMedium</option>
          </select>
        </label>
        <label>Terminal
          <select id="wiz-term"><option value="T3">T3</option><option value="T5A">T5A</option><option value="T5B">T5B</option><option value="T2">T2</option><option value="T4">T4</option></select>
        </label>
        <label>Time (min UTC) <input id="wiz-min" type="number" min="360" max="1350" value="540" /></label>
        <label>Passengers <input id="wiz-pax" type="number" min="40" max="480" value="220" /></label>
        <button id="wiz-add-flight" class="btn btn-primary">+ Append Movement</button>
      </div>

      <div class="wizard-closure-bar">
        <span>Inject Closure Event:</span>
        <select id="wiz-cls-rwy"><option value="South">South (27L)</option><option value="North">North (27R)</option></select>
        <label>Start min <input id="wiz-cls-start" type="number" min="360" max="1320" value="${closureStartMin}" /></label>
        <label>Duration min <input id="wiz-cls-dur" type="number" min="15" max="180" value="${closureDurationMin}" /></label>
        <button id="wiz-export-to-json" class="btn">Stage into JSON Editor</button>
        <button id="wiz-rehearse-now" class="btn btn-accent">Build &amp; Rehearse Draft</button>
      </div>

      <table>
        <thead><tr><th>Callsign</th><th>Kind</th><th>Wake</th><th>Terminal</th><th>Station</th><th>Sched</th><th>Payload</th><th>Action</th></tr></thead>
        <tbody>${rows}</tbody>
      </table>
    `;

    container.querySelector("#wiz-add-flight")?.addEventListener("click", () => {
      const cs = (container.querySelector("#wiz-callsign") as HTMLInputElement).value.trim() || "BAW999";
      const carrier = (container.querySelector("#wiz-carrier") as HTMLInputElement).value.trim() || "BAW";
      const kind = (container.querySelector("#wiz-kind") as HTMLSelectElement).value as "arrival" | "departure";
      const wake = (container.querySelector("#wiz-wake") as HTMLSelectElement).value as WizardDraftFlight["wake"];
      const terminal = (container.querySelector("#wiz-term") as HTMLSelectElement).value as WizardDraftFlight["terminal"];
      const min = Number((container.querySelector("#wiz-min") as HTMLInputElement).value) || 540;
      const pax = Number((container.querySelector("#wiz-pax") as HTMLInputElement).value) || 180;
      draftFlights.push({
        flight_id: `WIZ-${draftFlights.length + 105}`,
        callsign: cs,
        carrier_code: carrier,
        kind,
        wake,
        terminal,
        station: kind === "arrival" ? "ORD" : "ZRH",
        minute_of_day: min,
        pax,
        lifeline: false,
      });
      render();
    });

    container.querySelectorAll<HTMLButtonElement>("[data-remove-idx]").forEach((btn) => {
      btn.addEventListener("click", () => {
        const idx = Number(btn.dataset.removeIdx ?? -1);
        if (idx >= 0 && idx < draftFlights.length) {
          draftFlights.splice(idx, 1);
          render();
        }
      });
    });

    const buildBundle = (): ScenarioBundle | null => {
      const base = getBaseScenario();
      if (!base) return null;
      closureRunway = (container.querySelector("#wiz-cls-rwy") as HTMLSelectElement).value as PhysicalRunway;
      closureStartMin = Number((container.querySelector("#wiz-cls-start") as HTMLInputElement).value) || 520;
      closureDurationMin = Number((container.querySelector("#wiz-cls-dur") as HTMLInputElement).value) || 35;

      const clone: ScenarioBundle = JSON.parse(JSON.stringify(base)) as ScenarioBundle;
      clone.scenario_id = `${base.scenario_id}-wizard`;
      clone.title = `${base.title} (Wizard Draft)`;

      const existingIds = new Set(clone.flights.map((f) => f.flight_id));
      for (const df of draftFlights) {
        if (existingIds.has(df.flight_id)) continue;
        const sched = clone.horizon.start - (clone.horizon.start % 86400) + df.minute_of_day * 60;
        clone.flights.push({
          flight_id: df.flight_id,
          callsign: df.callsign,
          carrier_code: df.carrier_code,
          kind: df.kind,
          wake: df.wake,
          qc_band: df.wake === "SuperHeavy" ? "Qc2" : "Qc05",
          tail_id: clone.flights[0]?.tail_id ?? "G-WIZ01",
          terminal: df.terminal,
          origin_or_dest_iata: df.station,
          scheduled_time: sched,
          passenger_count: df.pax,
          is_long_haul: df.wake === "SuperHeavy" || df.wake === "UpperHeavy",
          is_protected_lifeline: df.lifeline,
          bank_wave_id: "WIZARD-BANK",
          provenance: "authored_scenario_row",
        });
      }
      const clsStart = clone.horizon.start - (clone.horizon.start % 86400) + closureStartMin * 60;
      const clsEnd = clsStart + closureDurationMin * 60;
      clone.events.push({
        seq: clone.events.length + 1,
        event_id: `WIZ-CLS-${clone.events.length + 1}`,
        known_at: Math.max(clone.horizon.start, clsStart - 1200),
        effective_at: clsStart,
        kind: {
          RunwayClosure: {
            runway: closureRunway,
            window: { start: clsStart, end: clsEnd },
            reason: "wizard_authored_closure",
          },
        },
        payload_sha256: "",
      });
      return clone;
    };

    container.querySelector("#wiz-export-to-json")?.addEventListener("click", () => {
      const b = buildBundle();
      if (b) callbacks.onApplyToEditor(b);
    });

    container.querySelector("#wiz-rehearse-now")?.addEventListener("click", async () => {
      const b = buildBundle();
      if (b) await callbacks.onRunRehearsal(b);
    });
  }

  render();
}
