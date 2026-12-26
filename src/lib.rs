//! Explains in plain English why a computer is slow.
//!
//! The flow is one line: [`collect`] a [`snapshot`], run the [`rules`], print the causes.

pub mod apps;
pub mod collect;
pub mod config;
pub mod demo;
pub mod fix;
pub mod fmt;
pub mod history;
pub mod report;
pub mod rules;
pub mod score;
pub mod share;
pub mod snapshot;
pub mod style;
