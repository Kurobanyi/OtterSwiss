//! Enumeración de conexiones TCP y sockets UDP con resolución del proceso dueño (IPv4 e IPv6).

use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER;
use windows::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCP6ROW_OWNER_PID, MIB_TCP6TABLE_OWNER_PID,
    MIB_TCPROW_OWNER_PID, MIB_TCPTABLE_OWNER_PID, MIB_UDP6ROW_OWNER_PID, MIB_UDP6TABLE_OWNER_PID,
    MIB_UDPROW_OWNER_PID, MIB_UDPTABLE_OWNER_PID, TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID,
};
use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6};

use crate::core::monitor::{ConnectionSnapshot, NetworkProtocol, TcpState};
use crate::core::platform::memory::AlignedBuf;

/// Obtiene la lista completa de conexiones activas cruzando cada PID con su nombre de proceso si está disponible.
pub fn list_network_connections(process_names: &HashMap<u32, String>) -> Vec<ConnectionSnapshot> {
    let mut conns = Vec::with_capacity(128);

    collect_tcp_v4(&mut conns, process_names);
    collect_tcp_v6(&mut conns, process_names);
    collect_udp_v4(&mut conns, process_names);
    collect_udp_v6(&mut conns, process_names);

    conns.sort_by(|a, b| {
        a.protocol
            .cmp_key()
            .cmp(&b.protocol.cmp_key())
            .then_with(|| a.local_addr.cmp(&b.local_addr))
    });

    conns
}

impl NetworkProtocol {
    fn cmp_key(self) -> u8 {
        match self {
            Self::Tcp => 0,
            Self::Udp => 1,
        }
    }
}

fn map_tcp_state(state: u32) -> TcpState {
    match state {
        1 => TcpState::Closed,
        2 => TcpState::Listen,
        3 => TcpState::SynSent,
        4 => TcpState::SynReceived,
        5 => TcpState::Established,
        6 => TcpState::FinWait1,
        7 => TcpState::FinWait2,
        8 => TcpState::CloseWait,
        9 => TcpState::Closing,
        10 => TcpState::LastAck,
        11 => TcpState::TimeWait,
        12 => TcpState::DeleteTcb,
        _ => TcpState::Unknown,
    }
}

fn collect_tcp_v4(out: &mut Vec<ConnectionSnapshot>, names: &HashMap<u32, String>) {
    let mut size = 0u32;
    // SAFETY: consulta previa del tamaño necesario con puntero nulo.
    let _ = unsafe {
        GetExtendedTcpTable(
            None,
            &mut size,
            false,
            AF_INET.0 as u32,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        )
    };
    if size == 0 {
        return;
    }

    let mut buf = AlignedBuf::zeroed(size as usize + 256);
    // SAFETY: `buf` está alineado a 8 y tiene el tamaño devuelto por la llamada anterior.
    let res = unsafe {
        GetExtendedTcpTable(
            Some(buf.as_mut_ptr().cast()),
            &mut size,
            false,
            AF_INET.0 as u32,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        )
    };

    if res != 0 && res != ERROR_INSUFFICIENT_BUFFER.0 {
        return;
    }

    // SAFETY: el búfer contiene la cabecera `MIB_TCPTABLE_OWNER_PID`.
    let table = unsafe { &*(buf.as_ptr().cast::<MIB_TCPTABLE_OWNER_PID>()) };
    let count = table.dwNumEntries as usize;
    let row_size = std::mem::size_of::<MIB_TCPROW_OWNER_PID>();
    if count.saturating_mul(row_size) > buf.len() {
        return;
    }

    // SAFETY: slice válido hacia el arreglo de filas alineadas.
    let rows = unsafe { std::slice::from_raw_parts(table.table.as_ptr(), count) };
    for row in rows {
        let local_ip = Ipv4Addr::from(row.dwLocalAddr.to_be());
        let local_port = u16::from_be(row.dwLocalPort as u16);
        let remote_ip = Ipv4Addr::from(row.dwRemoteAddr.to_be());
        let remote_port = u16::from_be(row.dwRemotePort as u16);

        let remote_addr = if remote_port > 0 || !remote_ip.is_unspecified() {
            Some(SocketAddr::new(IpAddr::V4(remote_ip), remote_port))
        } else {
            None
        };

        let pid = row.dwOwningPid;
        let process_name = names.get(&pid).cloned();

        out.push(ConnectionSnapshot {
            protocol: NetworkProtocol::Tcp,
            local_addr: SocketAddr::new(IpAddr::V4(local_ip), local_port),
            remote_addr,
            state: Some(map_tcp_state(row.dwState)),
            pid,
            process_name,
        });
    }
}

fn collect_tcp_v6(out: &mut Vec<ConnectionSnapshot>, names: &HashMap<u32, String>) {
    let mut size = 0u32;
    // SAFETY: consulta previa del tamaño necesario para TCP IPv6.
    let _ = unsafe {
        GetExtendedTcpTable(
            None,
            &mut size,
            false,
            AF_INET6.0 as u32,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        )
    };
    if size == 0 {
        return;
    }

    let mut buf = AlignedBuf::zeroed(size as usize + 256);
    // SAFETY: `buf` alineado con capacidad informada en `size`.
    let res = unsafe {
        GetExtendedTcpTable(
            Some(buf.as_mut_ptr().cast()),
            &mut size,
            false,
            AF_INET6.0 as u32,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        )
    };

    if res != 0 {
        return;
    }

    // SAFETY: el búfer contiene `MIB_TCP6TABLE_OWNER_PID`.
    let table = unsafe { &*(buf.as_ptr().cast::<MIB_TCP6TABLE_OWNER_PID>()) };
    let count = table.dwNumEntries as usize;
    let row_size = std::mem::size_of::<MIB_TCP6ROW_OWNER_PID>();
    if count.saturating_mul(row_size) > buf.len() {
        return;
    }

    // SAFETY: slice de filas válidas devueltas por la API.
    let rows = unsafe { std::slice::from_raw_parts(table.table.as_ptr(), count) };
    for row in rows {
        let local_ip = Ipv6Addr::from(row.ucLocalAddr);
        let local_port = u16::from_be(row.dwLocalPort as u16);
        let remote_ip = Ipv6Addr::from(row.ucRemoteAddr);
        let remote_port = u16::from_be(row.dwRemotePort as u16);

        let remote_addr = if remote_port > 0 || !remote_ip.is_unspecified() {
            Some(SocketAddr::new(IpAddr::V6(remote_ip), remote_port))
        } else {
            None
        };

        let pid = row.dwOwningPid;
        let process_name = names.get(&pid).cloned();

        out.push(ConnectionSnapshot {
            protocol: NetworkProtocol::Tcp,
            local_addr: SocketAddr::new(IpAddr::V6(local_ip), local_port),
            remote_addr,
            state: Some(map_tcp_state(row.dwState)),
            pid,
            process_name,
        });
    }
}

fn collect_udp_v4(out: &mut Vec<ConnectionSnapshot>, names: &HashMap<u32, String>) {
    let mut size = 0u32;
    // SAFETY: consulta de tamaño necesario para UDP IPv4.
    let _ = unsafe {
        GetExtendedUdpTable(
            None,
            &mut size,
            false,
            AF_INET.0 as u32,
            UDP_TABLE_OWNER_PID,
            0,
        )
    };
    if size == 0 {
        return;
    }

    let mut buf = AlignedBuf::zeroed(size as usize + 256);
    // SAFETY: búfer alineado con tamaño suficiente.
    let res = unsafe {
        GetExtendedUdpTable(
            Some(buf.as_mut_ptr().cast()),
            &mut size,
            false,
            AF_INET.0 as u32,
            UDP_TABLE_OWNER_PID,
            0,
        )
    };

    if res != 0 {
        return;
    }

    // SAFETY: cabecera `MIB_UDPTABLE_OWNER_PID`.
    let table = unsafe { &*(buf.as_ptr().cast::<MIB_UDPTABLE_OWNER_PID>()) };
    let count = table.dwNumEntries as usize;
    let row_size = std::mem::size_of::<MIB_UDPROW_OWNER_PID>();
    if count.saturating_mul(row_size) > buf.len() {
        return;
    }

    // SAFETY: slice de filas devueltas.
    let rows = unsafe { std::slice::from_raw_parts(table.table.as_ptr(), count) };
    for row in rows {
        let local_ip = Ipv4Addr::from(row.dwLocalAddr.to_be());
        let local_port = u16::from_be(row.dwLocalPort as u16);
        let pid = row.dwOwningPid;
        let process_name = names.get(&pid).cloned();

        out.push(ConnectionSnapshot {
            protocol: NetworkProtocol::Udp,
            local_addr: SocketAddr::new(IpAddr::V4(local_ip), local_port),
            remote_addr: None,
            state: None,
            pid,
            process_name,
        });
    }
}

fn collect_udp_v6(out: &mut Vec<ConnectionSnapshot>, names: &HashMap<u32, String>) {
    let mut size = 0u32;
    // SAFETY: consulta de tamaño necesario para UDP IPv6.
    let _ = unsafe {
        GetExtendedUdpTable(
            None,
            &mut size,
            false,
            AF_INET6.0 as u32,
            UDP_TABLE_OWNER_PID,
            0,
        )
    };
    if size == 0 {
        return;
    }

    let mut buf = AlignedBuf::zeroed(size as usize + 256);
    // SAFETY: búfer alineado con tamaño suficiente.
    let res = unsafe {
        GetExtendedUdpTable(
            Some(buf.as_mut_ptr().cast()),
            &mut size,
            false,
            AF_INET6.0 as u32,
            UDP_TABLE_OWNER_PID,
            0,
        )
    };

    if res != 0 {
        return;
    }

    // SAFETY: cabecera `MIB_UDP6TABLE_OWNER_PID`.
    let table = unsafe { &*(buf.as_ptr().cast::<MIB_UDP6TABLE_OWNER_PID>()) };
    let count = table.dwNumEntries as usize;
    let row_size = std::mem::size_of::<MIB_UDP6ROW_OWNER_PID>();
    if count.saturating_mul(row_size) > buf.len() {
        return;
    }

    // SAFETY: slice de filas devueltas.
    let rows = unsafe { std::slice::from_raw_parts(table.table.as_ptr(), count) };
    for row in rows {
        let local_ip = Ipv6Addr::from(row.ucLocalAddr);
        let local_port = u16::from_be(row.dwLocalPort as u16);
        let pid = row.dwOwningPid;
        let process_name = names.get(&pid).cloned();

        out.push(ConnectionSnapshot {
            protocol: NetworkProtocol::Udp,
            local_addr: SocketAddr::new(IpAddr::V6(local_ip), local_port),
            remote_addr: None,
            state: None,
            pid,
            process_name,
        });
    }
}
