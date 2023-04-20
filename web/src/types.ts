export type PhysicalRunway = "North" | "South";
export type FlowDirection = "westerly" | "easterly";
export type RunwayMode = "arrivals_only" | "departures_only" | "mixed_mode" | "closed";
export type MovementKind = "arrival" | "departure";
export type PolicyKind =
  | "nominal"
  | "fcfs"
  | "punctuality_only"
  | "deterministic_match"
  | "optimistic"
  | "rolling_robust"
  | "exact_window_oracle";

export interface TimeWindow {
  start: number;
  end: number;
}

export interface AlternationBlock {
  window: TimeWindow;
  flow: FlowDirection;
  north_mode: RunwayMode;
  south_mode: RunwayMode;
  rule_reason: string;
  switch_transition_buffer_secs: number;
}

export interface GateBank {
  terminal: string;
  total_stands: number;
  widebody_capable_stands: number;
  super_capable_stands: number;
}

export interface AirportProfile {
  schema_version: string;
  icao_code: string;
  name: string;
  alternation_blocks: AlternationBlock[];
  gate_banks: GateBank[];
  source_citations: string[];
}

export interface FlightLeg {
  flight_id: string;
  callsign: string;
  carrier_code: string;
  kind: MovementKind;
  wake: string;
  qc_band: string;
  tail_id: string;
  terminal: string;
  origin_or_dest_iata: string;
  scheduled_time: number;
  passenger_count: number;
  is_long_haul: boolean;
  is_protected_lifeline: boolean;
  bank_wave_id: string | null;
  provenance: string;
}

export interface TailRotationLink {
  tail_id: string;
  inbound_flight_id: string;
  outbound_flight_id: string;
  min_turnaround_secs: number;
  allow_tail_swap: boolean;
}

export interface PassengerConnection {
  connection_id: string;
  inbound_flight_id: string;
  outbound_flight_id: string;
  passenger_count: number;
  bank_id: string;
  high_value_bank: boolean;
}

export interface ScenarioEvent {
  seq: number;
  event_id: string;
  known_at: number;
  effective_at: number;
  kind: Record<string, unknown>;
  payload_sha256: string;
}

export interface ScenarioBundle {
  schema_version: string;
  scenario_id: string;
  title: string;
  description: string;
  seed: number;
  horizon: TimeWindow;
  airport: AirportProfile;
  flights: FlightLeg[];
  rotations: TailRotationLink[];
  connections: PassengerConnection[];
  events: ScenarioEvent[];
}

export interface FlightAssignment {
  flight_id: string;
  runway: PhysicalRunway;
  assigned_time: number;
  touchdown_or_takeoff_time: number;
  in_or_out_block_time: number;
  assigned_terminal: string;
  assigned_tail_id: string;
  deicing_secs: number;
  cancelled: boolean;
  was_frozen: boolean;
  churned: boolean;
  decision_known_at: number;
  delay_secs: number;
  occupancy_end_time: number;
}

export interface ConnectionOutcome {
  connection_id: string;
  inbound_flight_id: string;
  outbound_flight_id: string;
  passenger_count: number;
  available_transfer_secs: number;
  required_mct_secs: number;
  saved: boolean;
  recourse_cost: number;
}

export interface ScheduleMetrics {
  total_flights: number;
  completed_arrivals: number;
  completed_departures: number;
  cancelled_flights: number;
  infeasible_flights: number;
  total_delay_minutes: number;
  mean_delay_minutes: number;
  p95_delay_minutes: number;
  max_delay_minutes: number;
  schedule_churn_count: number;
  total_churn_minutes: number;
  connections_total_pax: number;
  connections_saved_pax: number;
  connections_missed_pax: number;
  missed_connection_recourse_cost: number;
  night_movements_count: number;
  night_qc_milli_used: number;
  carrier_fairness_jain: number;
  carrier_delay_gini: number;
  total_objective_cost: number;
  cvar95_recourse_cost: number;
}

export interface SchedulePlan {
  schema_version: string;
  engine_version: string;
  scenario_id: string;
  input_sha256: string;
  policy: PolicyKind;
  branch_id: string;
  assignments: FlightAssignment[];
  connection_outcomes: ConnectionOutcome[];
  metrics: ScheduleMetrics;
  plan_sha256: string;
}

export interface PlanVerificationSummary {
  policy: PolicyKind;
  passed: boolean;
  violation_count: number;
  violations: Array<{ code: string; message: string }>;
}

export interface RunResponse {
  scenario: ScenarioBundle;
  plan: SchedulePlan;
  verification: PlanVerificationSummary;
}

export interface PolicyComparisonRow {
  policy: PolicyKind;
  label: string;
  metrics: ScheduleMetrics;
  solver_wall_ms: number;
  plan_sha256: string;
}

export interface CompareResponse {
  scenario: ScenarioBundle;
  suite: {
    scenario_id: string;
    input_sha256: string;
    branch_id: string;
    rows: PolicyComparisonRow[];
    plans: SchedulePlan[];
  };
  verifications: PlanVerificationSummary[];
}

export interface PortfolioDemoReport {
  scenario_id: string;
  input_sha256: string;
  policy_a_label: string;
  policy_b_label: string;
  policy_a_metrics: ScheduleMetrics;
  policy_b_metrics: ScheduleMetrics;
  connections_saved_delta_pax: number;
  schedule_churn_delta_count: number;
  departure_cancellations_delta: number;
  both_locally_legal: boolean;
  verification: { passed: boolean; total_violations: number };
}

export interface NegativeControlSuiteReport {
  total_controls: number;
  all_rejected: boolean;
  cases: Array<{
    control_id: string;
    description: string;
    mutated_digest_still_valid: boolean;
    verifier_rejected: boolean;
    detected_error_codes: string[];
    sample_diagnostic: string;
  }>;
}
