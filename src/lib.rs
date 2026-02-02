//! Europa-Park `ResortPass` Gold availability checker.
//!
//! Checks the ticketshop product page periodically and sends a Telegram notification
//! when the yearly card becomes available.

pub mod checker;
pub mod config;
pub mod run_loop;
pub mod state;
pub mod telegram;

pub use config::Config;
pub use run_loop::run;
