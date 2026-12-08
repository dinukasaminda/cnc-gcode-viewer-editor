//! Dhorix MCP server: Model Context Protocol over stdio for Claude and other
//! agents.
//!
//! A small, dependency-free implementation of the MCP stdio transport
//! (newline-delimited JSON-RPC 2.0): `initialize`, `ping`, `tools/list` and
//! `tools/call`. Tools are thin wrappers over the engine crates (`dpo-io`,
//! `dpo-mesh`, `dpo-robot`) and run inside one workspace folder (see
//! [`workspace`]). The server never runs shell commands, external programs or
//! scripts, never replaces existing files, and labels every result with how it
//! was obtained.
mod edit_tools;
mod joint_tools;
mod model_tools;
mod motion_tools;
mod protocol;
mod robot_inputs;
mod robot_tools;
pub mod tools;
pub mod workspace;

pub use protocol::{Server, MAX_MESSAGE_BYTES, PROTOCOL_VERSIONS};

/// Tool failures, reported to the client as tool results with `isError`.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ToolError {
    #[error("{0}")]
    InvalidInput(String),
    #[error("{0}")]
    UnauthorizedPath(String),
    #[error("{0}")]
    NotFound(String),
    #[error("{0}")]
    Engine(String),
    #[error("unknown tool {0}")]
    UnknownTool(String),
}

impl ToolError {
    /// Error class from the Dhorix MCP specification.
    pub fn class(&self) -> &'static str {
        match self {
            Self::InvalidInput(_) | Self::NotFound(_) => "INVALID_INPUT",
            Self::UnauthorizedPath(_) => "UNAUTHORIZED_PATH",
            Self::Engine(_) => "SIMULATION_FAILED",
            Self::UnknownTool(_) => "UNSUPPORTED_CAPABILITY",
        }
    }
}

impl From<dpo_io::Error> for ToolError {
    fn from(error: dpo_io::Error) -> Self {
        Self::InvalidInput(error.to_string())
    }
}

impl From<dpo_robot::Error> for ToolError {
    fn from(error: dpo_robot::Error) -> Self {
        Self::Engine(error.to_string())
    }
}
