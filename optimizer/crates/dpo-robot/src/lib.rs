//! Robot lab engine (roadmap Phase 7B): a robot described as links and revolute
//! joints, forward kinematics, mass properties, quasi-static balance and joint
//! torques, parametric walking gaits, gait optimization, motor sizing and
//! single-joint PID dynamics. Our own algorithms; quasi-static results only
//! (see `docs/ROBOT_LAB_PLAN.md` for what is and is not modelled).
pub mod collision;
pub mod edit;
pub mod gait;
pub mod gravity;
pub mod joints;
pub mod kinematics;
pub mod model;
pub mod motion;
pub mod motion_fit;
pub mod motor;
pub mod optimize;
pub mod pid;
pub mod settle;
pub mod statics;
pub mod wave;
pub mod world;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Error {
    #[error("invalid robot or request: {0}")]
    Invalid(String),
    #[error("robot simulation cancelled")]
    Cancelled,
}

#[cfg(test)]
mod collision_tests;
#[cfg(test)]
mod gravity_tests;
#[cfg(test)]
mod joints_tests;
#[cfg(test)]
mod motion_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod world_tests;
