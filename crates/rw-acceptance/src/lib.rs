pub mod gates;
pub mod portfolio_demo;

pub use gates::{run_full_acceptance_campaign, AcceptanceReport, GateStatus};
pub use portfolio_demo::{run_portfolio_distinction_demo, PortfolioDemoReport};
