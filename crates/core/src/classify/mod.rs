//! Classification: user agents and traffic sources, done once at ingest, and
//! hosting networks, worked out when a report asks.

pub mod hosting;
pub mod source;
pub mod ua;

pub use hosting::HostingRules;
pub use source::{SourceRules, SourceType};
pub use ua::{UaCategory, UaClass};
