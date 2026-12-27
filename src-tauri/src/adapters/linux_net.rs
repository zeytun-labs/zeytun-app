//! Linux network facts for the Home network chip, latencies and diagnostics.
//! Reads `/proc` and `/sys` where it can and only shells out to tools every
//! desktop has (`ip`, `ping`), with optional `nmcli`/`iwgetid` for Wi-Fi names.
use std::process::Command;

/// The main routing table's default route: `(interface, gateway)`.
/// TUN (sing-box `auto_route`) uses its own policy tables, so this stays the
/// physical network even while TUN is on.
pub fn default_route() -> Option<(String, String)> {
    parse_default_route(&std::fs::read_to_string("/proc/net/route").ok()?)
}

pub(crate) fn parse_default_route(table: &str) -> Option<(String, String)> {
    const RTF_UP: u32 = 0x1;
    const RTF_GATEWAY: u32 = 0x2;
    table
        .lines()
        .skip(1)
        .filter_map(|line| {
            let cols: Vec<&str> = line.split_whitespace().collect();
            let (iface, dest, gateway, flags) =
                (cols.first()?, cols.get(1)?, cols.get(2)?, cols.get(3)?);
            let flags = u32::from_str_radix(flags, 16).ok()?;
            let metric: u32 = cols.get(6)?.parse().ok()?;
            if *dest != "00000000" || flags & (RTF_UP | RTF_GATEWAY) != RTF_UP | RTF_GATEWAY {
                return None;
            }
            // /proc prints the address as a little-endian hex u32.
            let ip = std::net::Ipv4Addr::from(u32::from_str_radix(gateway, 16).ok()?.swap_bytes());
            Some((metric, iface.to_string(), ip.to_string()))
        })
        .min_by_key(|(metric, _, _)| *metric)
        .map(|(_, iface, gateway)| (iface, gateway))
}

/// First global address of `iface` from `ip -o addr`.
pub fn interface_address(iface: &str, ipv6: bool) -> Option<String> {
    let out = Command::new("ip")
        .args([
            if ipv6 { "-6" } else { "-4" },
            "-o",
            "addr",
            "show",
            "dev",
            iface,
            "scope",
            "global",
        ])
        .output()
        .ok()?;
    parse_ip_addr(&String::from_utf8_lossy(&out.stdout))
}

pub(crate) fn parse_ip_addr(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        words.find(|w| *w == "inet" || *w == "inet6")?;
        Some(words.next()?.split('/').next()?.to_string())
    })
}

/// The DNS server the system actually asks. With systemd-resolved,
/// `/etc/resolv.conf` only names its local stub, so read the real upstreams.
pub fn dns_server() -> Option<String> {
    let stub = std::fs::read_to_string("/etc/resolv.conf")
        .ok()
        .and_then(|t| parse_nameserver(&t));
    match stub.as_deref() {
        Some(ip) if ip.starts_with("127.") => {
            std::fs::read_to_string("/run/systemd/resolve/resolv.conf")
                .ok()
                .and_then(|t| parse_nameserver(&t))
                .or(stub)
        }
        _ => stub,
    }
}

pub(crate) fn parse_nameserver(resolv_conf: &str) -> Option<String> {
    resolv_conf.lines().find_map(|line| {
        let line = line.split('#').next()?.trim();
        let rest = line.strip_prefix("nameserver")?;
        let ip = rest.trim();
        (!ip.is_empty() && rest.starts_with([' ', '\t'])).then(|| ip.to_string())
    })
}

/// `"wifi"`, `"cellular"` or `"ethernet"` for an interface.
pub fn network_type(iface: &str) -> &'static str {
    if std::path::Path::new("/sys/class/net")
        .join(iface)
        .join("wireless")
        .exists()
    {
        "wifi"
    } else if iface.starts_with("wwan") || iface.starts_with("ppp") || iface.starts_with("usb") {
        "cellular"
    } else {
        "ethernet"
    }
}

/// Wi-Fi network name, from NetworkManager or wireless-tools when present.
pub fn wifi_name(iface: &str) -> Option<String> {
    let nm = Command::new("nmcli")
        .args(["-t", "-g", "GENERAL.CONNECTION", "device", "show", iface])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
    let name = nm.filter(|n| !n.is_empty() && n != "--").or_else(|| {
        let out = Command::new("iwgetid").args([iface, "-r"]).output().ok()?;
        let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
        (!name.is_empty()).then_some(name)
    })?;
    Some(name)
}

/// What the network chip shows: `Wi-Fi (Name)`, `Wi-Fi`, `Cellular` or `Ethernet`.
pub fn display_name(iface: &str) -> String {
    match network_type(iface) {
        "wifi" => wifi_name(iface).map_or_else(|| "Wi-Fi".into(), |n| format!("Wi-Fi ({n})")),
        "cellular" => "Cellular".into(),
        _ => "Ethernet".into(),
    }
}

/// One ping, from `local_ip` when given so TUN routing is bypassed.
/// Ubuntu, Fedora and Arch allow unprivileged ICMP (`ping_group_range`).
pub fn ping(host: &str, local_ip: Option<&str>) -> Option<u64> {
    let mut cmd = Command::new("ping");
    cmd.args(["-c", "1", "-W", "2"]);
    if let Some(ip) = local_ip {
        cmd.args(["-I", ip]);
    }
    let out = cmd.arg(host).output().ok()?;
    parse_ping_ms(&String::from_utf8_lossy(&out.stdout))
}

pub(crate) fn parse_ping_ms(output: &str) -> Option<u64> {
    output.lines().find_map(|line| {
        let after = &line[line.find("time=")? + 5..];
        let num: String = after
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .collect();
        num.parse::<f64>().ok().map(|v| (v.round() as u64).max(1))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_route_picks_lowest_metric_gateway() {
        let table =
            "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\t\tMTU\tWindow\tIRTT\n\
            wlp2s0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\t0\t0\t0\n\
            enp3s0\t00000000\t0100000A\t0003\t0\t0\t100\t00000000\t0\t0\t0\n\
            enp3s0\t0000000A\t00000000\t0001\t0\t0\t100\t00FFFFFF\t0\t0\t0\n";
        assert_eq!(
            parse_default_route(table),
            Some(("enp3s0".into(), "10.0.0.1".into()))
        );
        assert_eq!(parse_default_route("Iface\tDestination\n"), None);
    }

    #[test]
    fn reads_first_address_and_nameserver() {
        let ip =
            "2: wlp2s0    inet 192.168.1.23/24 brd 192.168.1.255 scope global dynamic wlp2s0\n";
        assert_eq!(parse_ip_addr(ip).as_deref(), Some("192.168.1.23"));
        let ip6 = "2: wlp2s0    inet6 2001:db8::5/64 scope global\n";
        assert_eq!(parse_ip_addr(ip6).as_deref(), Some("2001:db8::5"));
        let conf = "# generated\nsearch lan\nnameserverx 9.9.9.9\nnameserver 127.0.0.53 # stub\noptions edns0\n";
        assert_eq!(parse_nameserver(conf).as_deref(), Some("127.0.0.53"));
        assert_eq!(parse_nameserver("search lan\n"), None);
    }

    #[test]
    fn parses_linux_ping_output() {
        let out = "PING 1.1.1.1 (1.1.1.1) 56(84) bytes of data.\n64 bytes from 1.1.1.1: icmp_seq=1 ttl=57 time=12.6 ms\n";
        assert_eq!(parse_ping_ms(out), Some(13));
        assert_eq!(
            parse_ping_ms("64 bytes from 10.0.0.1: icmp_seq=1 ttl=64 time=0.231 ms"),
            Some(1)
        );
        assert_eq!(
            parse_ping_ms("1 packets transmitted, 0 received, 100% packet loss"),
            None
        );
    }
}
