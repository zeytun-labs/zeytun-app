//! Ports the core listens on for Zeytun itself: the Clash controller, the gRPC
//! service API, and the v2ray stats API.
//!
//! Each has a preferred number (see `constants`), but nothing guarantees it is
//! free: 9090 in particular is the default of many proxy tools and dev servers.
//! A taken port used to stop the core from starting at all ("external
//! controller listen error: bind: address already in use"). Now, right before
//! a fresh start, every port that is taken by another program is swapped for a
//! free one, and everything that talks to the core asks here for the current
//! number instead of using the constant.
//!
//! Only fresh starts choose. A config reload (SIGHUP) runs while our own core
//! holds the ports, so it must keep them; it just reads the current values.

use std::net::TcpListener;
use std::sync::atomic::{AtomicU16, Ordering};

use crate::core::constants::{CLASH_API_PORT, GRPC_API_PORT, LOCALHOST, V2RAY_API_PORT};

static CLASH: AtomicU16 = AtomicU16::new(CLASH_API_PORT);
static GRPC: AtomicU16 = AtomicU16::new(GRPC_API_PORT);
static V2RAY: AtomicU16 = AtomicU16::new(V2RAY_API_PORT);

pub fn clash() -> u16 {
    CLASH.load(Ordering::SeqCst)
}

pub fn grpc() -> u16 {
    GRPC.load(Ordering::SeqCst)
}

pub fn v2ray() -> u16 {
    V2RAY.load(Ordering::SeqCst)
}

pub fn grpc_endpoint() -> String {
    format!("http://{LOCALHOST}:{}", grpc())
}

/// Before starting the core (its old instance, if any, already stopped):
/// keep each port if it is free, else go back to the preferred one if that is
/// free, else take any free port. Stable across calls, so pre-staging the
/// config and the start that follows produce the same file.
///
/// `controller_host` is where the controller listens (the mixed inbound's
/// address, which may be 0.0.0.0 when sharing on the LAN).
pub fn choose(controller_host: &str) {
    for (slot, preferred, host, name) in [
        (&CLASH, CLASH_API_PORT, controller_host, "controller"),
        (&GRPC, GRPC_API_PORT, LOCALHOST, "gRPC API"),
        (&V2RAY, V2RAY_API_PORT, LOCALHOST, "stats API"),
    ] {
        let current = slot.load(Ordering::SeqCst);
        let chosen = pick(host, current, preferred);
        if chosen != current {
            crate::clog!("[core] {name} port {current} is taken; using {chosen}");
            slot.store(chosen, Ordering::SeqCst);
        }
    }
}

fn pick(host: &str, current: u16, preferred: u16) -> u16 {
    if is_free(host, current) {
        current
    } else if is_free(host, preferred) {
        preferred
    } else {
        any_free(host).unwrap_or(preferred)
    }
}

fn bind_host(host: &str) -> &str {
    if host.is_empty() {
        LOCALHOST
    } else {
        host
    }
}

fn is_free(host: &str, port: u16) -> bool {
    TcpListener::bind((bind_host(host), port)).is_ok()
}

fn any_free(host: &str) -> Option<u16> {
    let listener = TcpListener::bind((bind_host(host), 0)).ok()?;
    listener.local_addr().ok().map(|addr| addr.port())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_free_port_and_replaces_a_taken_one() {
        let held = TcpListener::bind((LOCALHOST, 0)).unwrap();
        let taken = held.local_addr().unwrap().port();
        let free = any_free(LOCALHOST).unwrap();

        assert_eq!(
            pick(LOCALHOST, free, taken),
            free,
            "a free current port stays"
        );
        let replaced = pick(LOCALHOST, taken, taken);
        assert_ne!(replaced, taken, "a taken port is swapped");
        assert!(is_free(LOCALHOST, replaced));
        assert_eq!(
            pick(LOCALHOST, taken, free),
            free,
            "back to the preferred one when free"
        );
    }
}
