//! Reads the OS socket tables and returns one [`RawListener`] per
//! `(port, protocol, pid)`.

use std::collections::BTreeMap;
use std::net::IpAddr;

use netstat2::{get_sockets_info, AddressFamilyFlags, ProtocolFlags, ProtocolSocketInfo, TcpState};

use crate::error::Result;
use crate::model::{Protocol, RawListener};

/// A single socket observation before merging.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Socket {
    pub protocol: Protocol,
    pub address: IpAddr,
    pub port: u16,
    pub pid: u32,
}

/// Lists listening TCP sockets, and bound UDP sockets when `include_udp` is set.
///
/// IPv4 and IPv6 sockets owned by the same process on the same port are merged
/// into a single [`RawListener`]. The result is sorted by port, then protocol,
/// then pid.
pub fn list_listeners(include_udp: bool) -> Result<Vec<RawListener>> {
    let mut protocols = ProtocolFlags::TCP;
    if include_udp {
        protocols |= ProtocolFlags::UDP;
    }
    let sockets = get_sockets_info(
        AddressFamilyFlags::IPV4 | AddressFamilyFlags::IPV6,
        protocols,
    )?;

    let flat = sockets.into_iter().flat_map(|info| {
        let socket = match info.protocol_socket_info {
            ProtocolSocketInfo::Tcp(tcp) if tcp.state == TcpState::Listen => {
                Some((Protocol::Tcp, tcp.local_addr, tcp.local_port))
            }
            ProtocolSocketInfo::Tcp(_) => None,
            ProtocolSocketInfo::Udp(udp) => Some((Protocol::Udp, udp.local_addr, udp.local_port)),
        };
        socket
            .into_iter()
            .flat_map(move |(protocol, address, port)| {
                info.associated_pids
                    .clone()
                    .into_iter()
                    .map(move |pid| Socket {
                        protocol,
                        address,
                        port,
                        pid,
                    })
            })
    });
    Ok(merge(flat))
}

/// Groups sockets by `(port, protocol, pid)`, collecting their addresses.
pub(crate) fn merge(sockets: impl IntoIterator<Item = Socket>) -> Vec<RawListener> {
    let mut groups: BTreeMap<(u16, Protocol, u32), Vec<IpAddr>> = BTreeMap::new();
    for s in sockets {
        groups
            .entry((s.port, s.protocol, s.pid))
            .or_default()
            .push(s.address);
    }
    groups
        .into_iter()
        .map(|((port, protocol, pid), mut addresses)| {
            addresses.sort_by_key(|a| (a.is_ipv6(), *a));
            addresses.dedup();
            RawListener {
                port,
                protocol,
                addresses,
                pid,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, Ipv6Addr};

    fn sock(protocol: Protocol, address: IpAddr, port: u16, pid: u32) -> Socket {
        Socket {
            protocol,
            address,
            port,
            pid,
        }
    }

    const V4_ANY: IpAddr = IpAddr::V4(Ipv4Addr::UNSPECIFIED);
    const V6_ANY: IpAddr = IpAddr::V6(Ipv6Addr::UNSPECIFIED);
    const V4_LO: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

    #[test]
    fn merges_ipv4_and_ipv6_for_same_port_and_pid() {
        let merged = merge([
            sock(Protocol::Tcp, V6_ANY, 5173, 10),
            sock(Protocol::Tcp, V4_ANY, 5173, 10),
        ]);
        assert_eq!(
            merged,
            vec![RawListener {
                port: 5173,
                protocol: Protocol::Tcp,
                addresses: vec![V4_ANY, V6_ANY],
                pid: 10,
            }]
        );
    }

    #[test]
    fn keeps_different_pids_and_protocols_apart() {
        let merged = merge([
            sock(Protocol::Tcp, V4_ANY, 3000, 1),
            sock(Protocol::Tcp, V4_ANY, 3000, 2),
            sock(Protocol::Udp, V4_ANY, 3000, 1),
        ]);
        let keys: Vec<_> = merged.iter().map(|l| (l.port, l.protocol, l.pid)).collect();
        assert_eq!(
            keys,
            vec![
                (3000, Protocol::Tcp, 1),
                (3000, Protocol::Tcp, 2),
                (3000, Protocol::Udp, 1)
            ]
        );
    }

    #[test]
    fn deduplicates_addresses_and_sorts_by_port() {
        let merged = merge([
            sock(Protocol::Tcp, V4_LO, 8080, 7),
            sock(Protocol::Tcp, V4_LO, 8080, 7),
            sock(Protocol::Tcp, V4_LO, 80, 7),
        ]);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].port, 80);
        assert_eq!(merged[1].addresses, vec![V4_LO]);
    }

    #[test]
    fn finds_own_listener() -> Result<()> {
        let listener =
            std::net::TcpListener::bind("127.0.0.1:0").map_err(netstat2::error::Error::from)?;
        let port = listener
            .local_addr()
            .map_err(netstat2::error::Error::from)?
            .port();
        let found = list_listeners(false)?
            .into_iter()
            .any(|l| l.port == port && l.pid == std::process::id());
        assert!(found);
        Ok(())
    }
}
