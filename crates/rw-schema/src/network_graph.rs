use crate::error::{RwError, RwResult};
use crate::event_log::ScenarioBundle;
use crate::flight::FlightLeg;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DependencyEdgeKind {
    TailRotation,
    PassengerConnection,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HubDependencyEdge {
    pub from_flight_id: String,
    pub to_flight_id: String,
    pub kind: DependencyEdgeKind,
    pub min_slack_secs: i64,
    pub weight_value: i64,
}

/// Directed acyclic dependency graph linking inbound arrivals to downstream departures
/// via both airframe tail rotations and passenger connection banks.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HubDependencyGraph {
    pub scenario_id: String,
    pub node_count: usize,
    pub edges: Vec<HubDependencyEdge>,
    pub topological_order: Vec<String>,
    pub max_fanout_flight: Option<String>,
    pub max_fanout_degree: usize,
}

impl HubDependencyGraph {
    pub fn build(scenario: &ScenarioBundle) -> RwResult<Self> {
        let f_map: BTreeMap<&str, &FlightLeg> = scenario
            .flights
            .iter()
            .map(|f| (f.flight_id.as_str(), f))
            .collect();

        let mut edges = Vec::new();
        let mut adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        let mut indegree: BTreeMap<&str, usize> = BTreeMap::new();
        let mut fanout_score: BTreeMap<&str, usize> = BTreeMap::new();

        for f in &scenario.flights {
            indegree.insert(f.flight_id.as_str(), 0);
            adj.entry(f.flight_id.as_str()).or_default();
        }

        for r in &scenario.rotations {
            if f_map.contains_key(r.inbound_flight_id.as_str())
                && f_map.contains_key(r.outbound_flight_id.as_str())
            {
                edges.push(HubDependencyEdge {
                    from_flight_id: r.inbound_flight_id.clone(),
                    to_flight_id: r.outbound_flight_id.clone(),
                    kind: DependencyEdgeKind::TailRotation,
                    min_slack_secs: r.min_turnaround_secs,
                    weight_value: r.swap_penalty_cost,
                });
                adj.entry(r.inbound_flight_id.as_str())
                    .or_default()
                    .push(r.outbound_flight_id.as_str());
                *indegree.entry(r.outbound_flight_id.as_str()).or_insert(0) += 1;
                *fanout_score.entry(r.inbound_flight_id.as_str()).or_insert(0) += 1;
            }
        }

        for c in &scenario.connections {
            if let (Some(inb), Some(outb)) = (
                f_map.get(c.inbound_flight_id.as_str()),
                f_map.get(c.outbound_flight_id.as_str()),
            ) {
                let mct = c
                    .mct_override_secs
                    .unwrap_or_else(|| scenario.airport.lookup_mct_secs(inb.terminal, outb.terminal));
                edges.push(HubDependencyEdge {
                    from_flight_id: c.inbound_flight_id.clone(),
                    to_flight_id: c.outbound_flight_id.clone(),
                    kind: DependencyEdgeKind::PassengerConnection,
                    min_slack_secs: mct,
                    weight_value: (c.passenger_count as i64) * c.missed_rebook_cost_per_pax,
                });
                adj.entry(c.inbound_flight_id.as_str())
                    .or_default()
                    .push(c.outbound_flight_id.as_str());
                *indegree.entry(c.outbound_flight_id.as_str()).or_insert(0) += 1;
                *fanout_score.entry(c.inbound_flight_id.as_str()).or_insert(0) += 1;
            }
        }

        let mut q: VecDeque<&str> = indegree
            .iter()
            .filter_map(|(&id, &deg)| if deg == 0 { Some(id) } else { None })
            .collect();
        let mut topo = Vec::with_capacity(scenario.flights.len());
        while let Some(u) = q.pop_front() {
            topo.push(u.to_string());
            if let Some(nbrs) = adj.get(u) {
                for &v in nbrs {
                    if let Some(d) = indegree.get_mut(v) {
                        *d -= 1;
                        if *d == 0 {
                            q.push_back(v);
                        }
                    }
                }
            }
        }

        if topo.len() != scenario.flights.len() {
            return Err(RwError::validation(format!(
                "hub dependency graph contains cycle ({} of {} nodes ordered)",
                topo.len(),
                scenario.flights.len()
            )));
        }

        let (max_fanout_flight, max_fanout_degree) = fanout_score
            .into_iter()
            .max_by_key(|&(_, deg)| deg)
            .map(|(k, d)| (Some(k.to_string()), d))
            .unwrap_or((None, 0));

        Ok(Self {
            scenario_id: scenario.scenario_id.clone(),
            node_count: scenario.flights.len(),
            edges,
            topological_order: topo,
            max_fanout_flight,
            max_fanout_degree,
        })
    }

    /// Computes downstream reachable impact count from an initial delayed flight.
    pub fn downstream_impact_count(&self, root_flight_id: &str) -> usize {
        let mut adj: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for e in &self.edges {
            adj.entry(e.from_flight_id.as_str())
                .or_default()
                .push(e.to_flight_id.as_str());
        }
        let mut visited: BTreeSet<&str> = BTreeSet::new();
        let mut q = VecDeque::new();
        visited.insert(root_flight_id);
        q.push_back(root_flight_id);
        while let Some(u) = q.pop_front() {
            if let Some(nbrs) = adj.get(u) {
                for &v in nbrs {
                    if visited.insert(v) {
                        q.push_back(v);
                    }
                }
            }
        }
        visited.len().saturating_sub(1)
    }
}
