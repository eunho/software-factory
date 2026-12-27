//! An address for a hub that a test starts.

use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};

/// An address of `ip` that nothing listens at.
///
/// macOS cannot make a socket that children never inherit in one step. A child
/// that another test starts at that moment keeps the socket used here open. It
/// would take the first connection in place of the hub, and reset it when the
/// child ends. So an address that still answers is not used.
pub fn free_port(ip: IpAddr) -> std::io::Result<SocketAddr> {
    loop {
        let address = TcpListener::bind((ip, 0))?.local_addr()?;
        if TcpStream::connect(address).is_err() {
            return Ok(address);
        }
    }
}
