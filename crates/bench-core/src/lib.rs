//! The bench core: the rules for running a simulated scenario and checking the
//! result. It does no I/O: callers hand it text and get values back, so the
//! same core runs under the CLI, under tests and anywhere else.

pub mod bench;
pub mod build;
pub mod check;
pub mod error;
pub mod library;
pub mod part;
pub mod source;
