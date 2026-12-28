//! Finding the room servers of the same network, for the TCP/IP mode only:
//! a local network, or a virtual one such as Hamachi or Radmin VPN, which
//! gives each computer an address of its own. Nobody outside takes part.
//!
//! Who looks for games asks over UDP on every network card at once; each
//! room server of the usual port ([`DEFAULT_PORT`]) answers that it is there,
//! and its games are then asked over TCP, as at an address written by hand.
use super::{
    DEFAULT_PORT, FromServer, PROTOCOL, RoomInfo, ToServer,
    client::{Status, TcpDirect, Transport},
    pass::random,
    serve::{Handle, log},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket},
    thread::JoinHandle,
    time::{Duration, Instant},
};

/// How long the servers have to answer, and to tell their games.
const ANSWERS: Duration = Duration::from_millis(1200);
const GAMES: Duration = Duration::from_millis(2500);
/// The question goes out this often: one may get lost.
const AGAIN: Duration = Duration::from_millis(400);
/// The servers listened to in one search.
const SERVERS: usize = 32;

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "retzar")]
enum Word {
    /// Is there a room server?
    Who,
    Here {
        protocol: u32,
        port: u16,
        /// The same server answers on each of its networks.
        instance: String,
    },
}

/// The addresses of local networks and of the virtual ones: 25/8 is
/// Hamachi's, 26/8 Radmin VPN's, 100.64/10 that of others.
fn near(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || a == 25
                || a == 26
                || (a == 100 && (64..128).contains(&b))
        }
        IpAddr::V6(_) => false,
    }
}

/// Answer who asks, as long as the server is open. A computer that does not
/// let it listen can still be reached by its address.
pub(super) fn answer(server: &Handle) {
    let address = server.address;
    let socket = match UdpSocket::bind(address) {
        Ok(s) => s,
        Err(e) => return log(&format!("UDP {address}: {e}")),
    };
    let _ = socket.set_read_timeout(Some(Duration::from_millis(500)));
    let here = serde_json::to_vec(&Word::Here {
        protocol: PROTOCOL,
        port: address.port(),
        instance: random(9),
    })
    .unwrap_or_default();
    let server = server.clone();
    let _ = std::thread::Builder::new()
        .name("Ricerca".into())
        .spawn(move || {
            let mut buf = [0; 512];
            while !server.stopped() {
                match socket.recv_from(&mut buf) {
                    Ok((n, from)) if near(from.ip()) => {
                        if matches!(serde_json::from_slice(&buf[..n]), Ok(Word::Who)) {
                            let _ = socket.send_to(&here, from);
                        }
                    }
                    Ok(_) => {}
                    // On Windows an answer nobody took comes back as an
                    // error, at once.
                    Err(_) => std::thread::sleep(Duration::from_millis(5)),
                }
            }
        });
}

/// A room server found, with its rooms.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// host:port
    pub address: String,
    pub rooms: Vec<RoomInfo>,
}

/// A search on its way; it ends by itself.
pub struct Search(JoinHandle<Vec<Found>>);
impl Search {
    pub fn start(name: &str, version: &str) -> crate::Result<Self> {
        Self::on_port(DEFAULT_PORT, name, version)
    }
    fn on_port(port: u16, name: &str, version: &str) -> crate::Result<Self> {
        let (name, version) = (name.to_owned(), version.to_owned());
        let search = std::thread::Builder::new()
            .name("Cerca partite".into())
            .spawn(move || games(servers(port), &name, &version))?;
        Ok(Self(search))
    }
    pub fn done(&self) -> bool {
        self.0.is_finished()
    }
    /// What it found; it waits for the end of the search.
    pub fn found(self) -> Vec<Found> {
        self.0.join().unwrap_or_default()
    }
}

/// Where to ask: each card's own network, and this computer.
fn ways(port: u16) -> Vec<(Ipv4Addr, Vec<SocketAddr>)> {
    let to = |ip: Ipv4Addr| SocketAddr::from((ip, port));
    let mut ways = vec![(Ipv4Addr::LOCALHOST, vec![to(Ipv4Addr::LOCALHOST)])];
    for card in if_addrs::get_if_addrs().unwrap_or_default() {
        if let if_addrs::IfAddr::V4(v4) = card.addr
            && !v4.ip.is_loopback()
        {
            let mut all = vec![to(Ipv4Addr::BROADCAST)];
            all.extend(v4.broadcast.map(to));
            ways.push((v4.ip, all));
        }
    }
    ways
}

/// The servers that answer, each by the first of its addresses.
fn servers(port: u16) -> Vec<SocketAddr> {
    let sockets: Vec<(UdpSocket, Vec<SocketAddr>)> = ways(port)
        .into_iter()
        .filter_map(|(ip, to)| {
            let s = UdpSocket::bind((ip, 0)).ok()?;
            s.set_nonblocking(true).ok()?;
            s.set_broadcast(true).ok()?;
            Some((s, to))
        })
        .collect();
    let who = serde_json::to_vec(&Word::Who).unwrap_or_default();
    let mut found: BTreeMap<String, SocketAddr> = BTreeMap::new();
    let start = Instant::now();
    let mut asked: Option<Instant> = None;
    while start.elapsed() < ANSWERS {
        if asked.is_none_or(|t| t.elapsed() >= AGAIN) {
            asked = Some(Instant::now());
            for (socket, to) in &sockets {
                for to in to {
                    let _ = socket.send_to(&who, to);
                }
            }
        }
        for (socket, _) in &sockets {
            let mut buf = [0; 512];
            while let Ok((n, from)) = socket.recv_from(&mut buf) {
                if let Ok(Word::Here {
                    protocol, instance, port,
                }) = serde_json::from_slice(&buf[..n])
                    && protocol == PROTOCOL
                    && near(from.ip())
                    && found.len() < SERVERS
                {
                    // The address the others can use too, when there is one.
                    let at = SocketAddr::new(from.ip(), port);
                    let kept = found.entry(instance).or_insert(at);
                    if kept.ip().is_loopback() {
                        *kept = at;
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    found.into_values().collect()
}

/// The rooms of each server.
fn games(servers: Vec<SocketAddr>, name: &str, version: &str) -> Vec<Found> {
    let mut links: Vec<(String, TcpDirect, Option<Vec<RoomInfo>>)> = servers
        .into_iter()
        .filter_map(|a| {
            let address = a.to_string();
            let link = TcpDirect::open(&address, name, version).ok()?;
            link.send(&ToServer::List);
            Some((address, link, None))
        })
        .collect();
    let start = Instant::now();
    while start.elapsed() < GAMES {
        let mut waiting = false;
        for (_, link, rooms) in links.iter_mut().filter(|l| l.2.is_none()) {
            for m in link.poll() {
                if let FromServer::Rooms { rooms: r } = m {
                    *rooms = Some(r);
                }
            }
            waiting |= rooms.is_none() && !matches!(link.status(), Status::Closed { .. });
        }
        if !waiting {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    links
        .into_iter()
        .filter_map(|(address, _, rooms)| {
            Some(Found {
                address,
                rooms: rooms?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_of_this_network_is_found_with_its_rooms() {
        unsafe { std::env::set_var("RETZAR_SERVER_QUIET", "1") };
        let server = super::super::server::spawn("0.0.0.0:0").unwrap();
        let port = server.address.port();
        let host = TcpDirect::open(&format!("127.0.0.1:{port}"), "Ana", "1").unwrap();
        host.send(&ToServer::Create {
            name: "Prova".into(),
            password: String::new(),
            game: Default::default(),
            private: false,
            max: 0,
        });
        let start = Instant::now();
        while !host
            .poll()
            .iter()
            .any(|m| matches!(m, FromServer::Room { .. }))
        {
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
        let search = Search::on_port(port, "Bea", "1").unwrap();
        let found = search.found();
        // Once, though it answers on several addresses.
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].rooms[0].name, "Prova");
        assert!(found[0].address.ends_with(&format!(":{port}")));
        server.stop();
    }

    #[test]
    fn only_near_addresses_are_answered() {
        for (ip, is) in [
            ("192.168.1.20", true),
            ("10.0.0.3", true),
            ("25.40.1.2", true),
            ("26.7.8.9", true),
            ("127.0.0.1", true),
            ("8.8.8.8", false),
            ("100.63.0.1", false),
            ("100.64.0.1", true),
        ] {
            assert_eq!(near(ip.parse().unwrap()), is, "{ip}");
        }
    }
}
