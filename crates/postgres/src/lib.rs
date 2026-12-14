//! Separate catalog and destination infrastructure.

pub const REGISTRY: &str = include_str!("../migrations/catalog/0001_registry.sql");

pub const SYSTEM_IDENTITY: &str = include_str!("../migrations/system/0001_identity.sql");
pub mod access;
pub mod apply;
pub mod bootstrap;
mod compiler;
pub mod destination;
pub mod export;
pub mod plans;
pub mod records;
pub mod systems;
