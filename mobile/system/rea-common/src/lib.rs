use serde::{Deserialize, Serialize};
use zbus::zvariant::Type;

pub const BUS_NAME: &str = "org.realinux.Mobile1";
pub const PATH: &str = "/org/realinux/Mobile1";
pub const INTERFACE: &str = "org.realinux.Mobile1.Core";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Serialize, Deserialize, Type)]
pub struct SystemInfo {
    pub os: String,
    pub kernel: String,
    pub architecture: String,
    pub cpu: String,
    pub cpu_count: u32,
    pub memory_total_kib: u64,
    pub memory_available_kib: u64,
    pub root_capacity_bytes: u64,
    pub root_available_bytes: u64,
    pub uptime_seconds: u64,
}

#[derive(Debug, Serialize, Deserialize, Type)]
pub struct Health {
    pub status: String,
    pub config_status: String,
}
