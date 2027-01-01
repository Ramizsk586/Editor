pub mod coder_pty;
mod highlight;
mod state;

pub use highlight::{highlight_input, highlight_output};
pub use state::TerminalState;
