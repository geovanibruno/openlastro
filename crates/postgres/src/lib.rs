//! Separate catalog and destination infrastructure.

pub const REGISTRY: &str = include_str!("../migrations/catalog/0001_registry.sql");

pub const SYSTEM_IDENTITY: &str = include_str!("../migrations/system/0001_identity.sql");
pub mod access;
pub mod bootstrap;
pub mod destination;
pub mod systems;
