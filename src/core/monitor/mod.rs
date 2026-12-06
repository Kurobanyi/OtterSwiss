//! Monitor de procesos y conexiones de red en tiempo real.
//!
//! Muestreo eficiente de CPU, memoria y tasas de disco, protección contra terminación de
//! procesos críticos de Windows y tabla extendida de sockets TCP/UDP con identificación de procesos dueños.

pub mod connections;
pub mod firewall;
pub mod processes;
pub mod protect;

use std::net::SocketAddr;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub use connections::list_network_connections;
pub use processes::{ProcessCpuCache, collect_processes_snapshot};
pub use protect::{is_critical_system_process, terminate_process_safe};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProcessSnapshot {
    pub pid: u32,
    pub name: String,
    pub exe_path: Option<PathBuf>,
    pub cpu_percent: f32,
    pub memory_working_set_bytes: u64,
    pub disk_io_rate_bytes_sec: u64,
    pub is_critical: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NetworkProtocol {
    Tcp,
    Udp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TcpState {
    Closed,
    Listen,
    SynSent,
    SynReceived,
    Established,
    FinWait1,
    FinWait2,
    CloseWait,
    Closing,
    LastAck,
    TimeWait,
    DeleteTcb,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionSnapshot {
    pub protocol: NetworkProtocol,
    pub local_addr: SocketAddr,
    pub remote_addr: Option<SocketAddr>,
    pub state: Option<TcpState>,
    pub pid: u32,
    pub process_name: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct MonitorData {
    pub processes: Vec<ProcessSnapshot>,
    pub connections: Vec<ConnectionSnapshot>,
}
