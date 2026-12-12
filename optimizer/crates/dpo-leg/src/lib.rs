//! Quadruped leg gait simulator and input optimizer (Dhorix Prints → Quadruped
//! Leg). The web UI sends the current leg inputs; this crate replays a gait
//! (walk, run, stand, down) through the leg kinematics, the knee drive, the
//! servo torque–speed limit and the printed structure, then tunes the chosen
//! inputs with one of four algorithms so no servo or part is overloaded.
//!
//! Quasi-dynamic: foot reaction from a half-sine ground-force profile, link
//! weights and joint inertia (no Coriolis terms). Angles follow the TS model:
//! pitch from −Z, positive backward; X forward, Z up, hip pitch pivot at 0.
pub mod gait;
pub mod model;
pub mod objective;
pub mod opt;
pub mod sim;
pub mod stability;

pub use objective::{Assessment, Objectives};
pub use opt::{Request, Run, RunProgress, RunResult};
pub use sim::{simulate, SimReport};
pub use stability::Environment;

#[cfg(test)]
mod tests;
