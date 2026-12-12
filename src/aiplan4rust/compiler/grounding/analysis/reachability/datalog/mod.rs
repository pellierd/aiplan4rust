pub mod error;

pub(crate) mod context;
pub(crate) mod core;
mod encoder;
mod engine;
pub mod queries;
pub mod renderers;
pub mod saturation;
mod scratchpad;
pub mod segments;
pub mod settings;
pub(crate) mod state;

//pub use old_engine::DatalogEngine;
pub use engine::DatalogEngine;
