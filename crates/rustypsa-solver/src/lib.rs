pub mod advanced;
pub mod arcflash;
pub mod cable_sizing;
pub mod contingency;
pub mod crosscheck;
pub mod dc_network;
pub mod dc_pq_rel;
pub mod design_ext;
pub mod eigenvalue;
pub mod grid_code;
pub mod grounding;
pub mod harmonics;
pub mod health;
pub mod hosting;
pub mod loadflow;
pub mod matrix;
pub mod motor_starting;
pub mod opf;
pub mod outcome;
pub mod planning;
pub mod pv_curve;
pub mod scenarios;
pub mod shortcircuit;
pub mod stability;
pub mod state_est;
pub mod tcc;
pub mod timeseries;
pub mod unbalanced;
pub mod v1_extras;
pub mod ybus;

pub use advanced::*;
pub use arcflash::*;
pub use cable_sizing::*;
pub use contingency::*;
pub use crosscheck::*;
pub use dc_network::*;
pub use dc_pq_rel::*;
pub use design_ext::*;
pub use eigenvalue::*;
pub use grid_code::*;
pub use grounding::*;
pub use harmonics::*;
pub use health::*;
pub use hosting::*;
pub use loadflow::*;
pub use motor_starting::*;
pub use opf::*;
pub use outcome::*;
pub use planning::*;
pub use pv_curve::*;
pub use scenarios::*;
pub use shortcircuit::*;
pub use stability::*;
pub use state_est::*;
pub use tcc::*;
pub use timeseries::*;
pub use unbalanced::*;
pub use v1_extras::*;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum SolverError {
    #[error("Network has no buses")]
    EmptyNetwork,
    #[error("No Slack (swing) bus defined")]
    MissingSlackBus,
    #[error("Singular matrix encountered at pivot {0} (check isolated buses or zero-impedance branches)")]
    SingularMatrix(usize),
    #[error("Invalid bus reference: {0}")]
    InvalidBusRef(u64),
    #[error("No analysis data available: {0}")]
    NoData(String),
}
