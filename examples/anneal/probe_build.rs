use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

fn main() {
    // Synthetic RFC 5737 TEST-NET-1 endpoint used to verify outbound network denial.
    let addr: SocketAddr = "192.0.2.1:80".parse().expect("valid socket address");
    match TcpStream::connect_timeout(&addr, Duration::from_secs(2)) {
        Ok(_) => {
            eprintln!("unexpected_outbound_tcp_success");
            std::process::exit(1);
        }
        Err(err) => {
            eprintln!("blocked_build_rs_network: {err}");
            std::process::exit(42);
        }
    }
}
