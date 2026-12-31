//! Network diagnosis: gateway, DNS, internet reachability and open connections per process.
//!
//! A baseline snapshot can be saved before a repair and compared afterwards ("DNS lookup:
//! failed -> ok"). Read-only: nothing is changed, flushed or restarted here.

use crate::util;
use serde::{Deserialize, Serialize};
use std::net::TcpStream;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Conn {
    pub proto: String,
    pub local: String,
    pub remote: String,
    pub state: String,
    pub pid: Option<u32>,
    pub process: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Check {
    pub name: String,
    pub ok: Option<bool>,
    pub detail: String,
}

#[derive(Clone, Debug, Serialize, Default)]
pub struct NetReport {
    pub time: String,
    pub gateway: Option<String>,
    pub dns: Vec<String>,
    pub checks: Vec<Check>,
    pub connections: Vec<Conn>,
    pub baseline_diff: Vec<String>,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct BaselineCheck {
    pub name: String,
    pub ok: Option<bool>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Baseline {
    pub time: String,
    pub checks: Vec<BaselineCheck>,
    pub connections: usize,
    pub listening: usize,
}

fn baseline_path() -> std::path::PathBuf {
    util::data_dir().join("network-baseline.json")
}

pub fn save_baseline(r: &NetReport) -> Result<Baseline, String> {
    let b = Baseline {
        time: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
        checks: r.checks.iter().map(|c| BaselineCheck { name: c.name.clone(), ok: c.ok }).collect(),
        connections: r.connections.len(),
        listening: r.connections.iter().filter(|c| c.state.eq_ignore_ascii_case("listen")).count(),
    };
    let body = serde_json::to_string_pretty(&b).map_err(|e| e.to_string())?;
    std::fs::write(baseline_path(), body + "\n").map_err(|e| format!("could not save baseline: {e}"))?;
    Ok(b)
}

pub fn load_baseline() -> Option<Baseline> {
    std::fs::read_to_string(baseline_path()).ok().and_then(|s| serde_json::from_str(&s).ok())
}

fn state(ok: Option<bool>) -> &'static str {
    match ok {
        Some(true) => "ok",
        Some(false) => "failed",
        None => "unknown",
    }
}

/// Compare a saved baseline with the current report. Pure.
pub fn compare(b: &Baseline, r: &NetReport) -> Vec<String> {
    let mut out = Vec::new();
    for c in &r.checks {
        if let Some(old) = b.checks.iter().find(|x| x.name == c.name) {
            if old.ok != c.ok {
                out.push(format!("{}: {} -> {}", c.name, state(old.ok), state(c.ok)));
            }
        }
    }
    let listening = r.connections.iter().filter(|c| c.state.eq_ignore_ascii_case("listen")).count();
    if listening != b.listening {
        out.push(format!("Listening sockets: {} -> {} ({})", b.listening, listening, delta(listening as i64 - b.listening as i64)));
    }
    if r.connections.len() != b.connections {
        out.push(format!(
            "Connections: {} -> {} ({})",
            b.connections,
            r.connections.len(),
            delta(r.connections.len() as i64 - b.connections as i64)
        ));
    }
    out
}

fn delta(d: i64) -> String {
    if d >= 0 {
        format!("+{d}")
    } else {
        format!("{d}")
    }
}

// ---------------------------------------------------------------- parsers

/// Parse `ip route show default`: `default via 192.168.1.1 dev eth0 ...`.
pub fn parse_linux_gateway(out: &str) -> Option<String> {
    for line in out.lines() {
        let t: Vec<&str> = line.split_whitespace().collect();
        if t.first() == Some(&"default") {
            if let Some(i) = t.iter().position(|w| *w == "via") {
                if let Some(gw) = t.get(i + 1) {
                    return Some(gw.to_string());
                }
            }
        }
    }
    None
}

/// Parse `route -n get default` on macOS: line `gateway: 192.168.1.1`.
pub fn parse_macos_gateway(out: &str) -> Option<String> {
    out.lines().find_map(|l| l.trim().strip_prefix("gateway:").map(|g| g.trim().to_string())).filter(|g| !g.is_empty())
}

/// Parse `/etc/resolv.conf`: all `nameserver <ip>` lines.
pub fn parse_resolv_conf(out: &str) -> Vec<String> {
    let mut v: Vec<String> = out
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            let rest = l.strip_prefix("nameserver")?.trim();
            let ip = rest.split_whitespace().next().unwrap_or("");
            (!ip.is_empty()).then(|| ip.to_string())
        })
        .collect();
    v.dedup();
    v
}

/// Parse `scutil --dns`: lines like `nameserver[0] : 192.168.1.1`.
pub fn parse_scutil_dns(out: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for line in out.lines() {
        let l = line.trim();
        if l.starts_with("nameserver[") {
            if let Some(ip) = l.split(':').nth(1).map(str::trim).filter(|s| !s.is_empty()) {
                if !v.iter().any(|x| x == ip) {
                    v.push(ip.to_string());
                }
            }
        }
    }
    v
}

/// Parse the two-line output of the Windows network config query (gateway line, dns csv line).
pub fn parse_windows_netcfg(out: &str) -> (Option<String>, Vec<String>) {
    let lines: Vec<&str> = out.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let gw = lines.first().filter(|l| l.parse::<std::net::Ipv4Addr>().is_ok() && **l != "0.0.0.0").map(|s| s.to_string());
    let dns = lines
        .iter()
        .skip(if gw.is_some() { 1 } else { 0 })
        .flat_map(|l| l.split(','))
        .map(str::trim)
        .filter(|s| s.parse::<std::net::IpAddr>().is_ok())
        .map(String::from)
        .collect();
    (gw, dns)
}

/// Parse `ldconfig`-style? No: parse `ss -tulpn` output into connections.
pub fn parse_ss(out: &str) -> Vec<Conn> {
    let mut v = Vec::new();
    for line in out.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with("Netid") || t.starts_with("State") {
            continue;
        }
        let p: Vec<&str> = t.split_whitespace().collect();
        if p.len() < 6 {
            continue;
        }
        let proto = p[0];
        let state = p[1];
        let local = p[4].to_string();
        let remote = p[5].to_string();
        let rest = p[6..].join(" ");
        let process = rest.split("users:((").nth(1).and_then(|s| s.split('"').nth(1)).unwrap_or("").to_string();
        let pid = rest.split("pid=").nth(1).and_then(|s| s.split(|c: char| !c.is_ascii_digit()).next()).and_then(|s| s.parse::<u32>().ok());
        v.push(Conn { proto: proto.to_string(), local, remote, state: state.to_string(), pid, process });
    }
    v
}

/// Parse `lsof -nP -i` output.
pub fn parse_lsof_conns(out: &str) -> Vec<Conn> {
    let mut v = Vec::new();
    for line in out.lines() {
        let t = line.trim();
        if t.is_empty() || t.starts_with("COMMAND") {
            continue;
        }
        let p: Vec<&str> = t.split_whitespace().collect();
        if p.len() < 8 {
            continue;
        }
        let Some(pi) = p.iter().position(|w| *w == "TCP" || *w == "UDP") else { continue };
        let Some(name) = p.get(pi + 1) else { continue };
        let state = p.get(pi + 2).map(|s| s.trim_matches(['(', ')']).to_string()).unwrap_or_else(|| {
            if p[pi] == "UDP" {
                "Listen".into()
            } else {
                String::new()
            }
        });
        let (local, remote) = match name.split_once("->") {
            Some((l, r)) => (l.to_string(), r.to_string()),
            None => (name.to_string(), "*".to_string()),
        };
        v.push(Conn { proto: p[pi].to_lowercase(), local, remote, state, pid: p[1].parse::<u32>().ok(), process: p[0].to_string() });
    }
    v
}

/// Parse the JSON array produced by the Windows connection query.
pub fn parse_windows_conns_json(out: &str) -> Vec<Conn> {
    #[derive(Deserialize, Default)]
    #[serde(default, rename_all = "PascalCase")]
    struct Raw {
        proto: String,
        local: String,
        remote: String,
        state: String,
        pid: Option<u32>,
        process: Option<String>,
    }
    let Ok(v) = serde_json::from_str::<serde_json::Value>(out.trim()) else { return Vec::new() };
    let arr = match v {
        serde_json::Value::Array(a) => a,
        serde_json::Value::Object(_) => vec![v],
        _ => return Vec::new(),
    };
    arr.iter()
        .filter_map(|x| serde_json::from_value::<Raw>(x.clone()).ok())
        .filter(|r| !r.proto.is_empty())
        .map(|r| Conn {
            proto: r.proto.to_lowercase(),
            local: r.local,
            remote: r.remote,
            state: r.state,
            pid: r.pid.filter(|p| *p > 0),
            process: r.process.unwrap_or_default(),
        })
        .collect()
}

/// Does `nslookup example.com` show an answer? Pure.
pub fn dns_lookup_ok(out: &str) -> bool {
    let l = out.to_lowercase();
    if l.contains("can't find") || l.contains("nxdomain") || l.contains("timed out") || l.contains("no servers could be reached") {
        return false;
    }
    l.contains("address:") || l.contains("addresses:")
}

/// Extract the first reply time in milliseconds from ping output. Pure.
pub fn parse_ping_ms(out: &str) -> Option<f64> {
    let low = out.to_lowercase();
    if let Some(i) = low.find("time=").or_else(|| low.find("time<")) {
        let rest = &low[i + 5..];
        if low[i + 4..].starts_with('<') || low.as_bytes().get(i + 4) == Some(&b'<') {
            return Some(1.0);
        }
        let num: String = rest.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
        return num.parse().ok();
    }
    None
}

// ---------------------------------------------------------------- live checks

fn gateway_and_dns() -> (Option<String>, Vec<String>) {
    #[cfg(windows)]
    {
        let script = r#"$ErrorActionPreference='SilentlyContinue';
$g=(Get-NetRoute -DestinationPrefix '0.0.0.0/0' | Sort-Object RouteMetric,InterfaceMetric | Select-Object -First 1).NextHop;
$d=@(Get-DnsClientServerAddress -AddressFamily IPv4 | Where-Object {$_.ServerAddresses} | ForEach-Object {$_.ServerAddresses});
[Console]::Out.Write($g + "`n" + ($d -join ','))"#;
        let out = util::ps(script).unwrap_or_default();
        parse_windows_netcfg(&out)
    }
    #[cfg(target_os = "linux")]
    {
        let gw = util::run("ip", &["route", "show", "default"]).ok().and_then(|o| parse_linux_gateway(&o));
        let dns = std::fs::read_to_string("/etc/resolv.conf").map(|s| parse_resolv_conf(&s)).unwrap_or_default();
        (gw, dns)
    }
    #[cfg(target_os = "macos")]
    {
        let gw = util::run("route", &["-n", "get", "default"]).ok().and_then(|o| parse_macos_gateway(&o));
        let dns = util::run("scutil", &["--dns"]).ok().map(|o| parse_scutil_dns(&o)).unwrap_or_default();
        (gw, dns)
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        (None, Vec::new())
    }
}

fn ping(gw: &str) -> (bool, Option<f64>) {
    #[cfg(windows)]
    let (code, out) = util::run_status("ping", &["-n", "1", "-w", "1500", gw]);
    #[cfg(target_os = "linux")]
    let (code, out) = util::run_status("ping", &["-c", "1", "-W", "2", gw]);
    #[cfg(target_os = "macos")]
    let (code, out) = util::run_status("ping", &["-c", "1", "-t", "2", gw]);
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    let (code, out): (i32, String) = (-1, String::new());
    let ms = parse_ping_ms(&out);
    let ok = code == 0 || out.to_lowercase().contains("ttl=");
    (ok, ms)
}

fn connections() -> Vec<Conn> {
    #[cfg(windows)]
    {
        let script = r#"$ErrorActionPreference='SilentlyContinue';
$a=@(Get-NetTCPConnection | Where-Object { $_.State -eq 'Listen' -or $_.State -eq 'Established' } | Select-Object -First 400 | ForEach-Object {
  $p=Get-Process -Id $_.OwningProcess -ErrorAction SilentlyContinue;
  [pscustomobject]@{Proto='tcp';Local="$($_.LocalAddress):$($_.LocalPort)";Remote="$($_.RemoteAddress):$($_.RemotePort)";State=[string]$_.State;Pid=[int]$_.OwningProcess;Process=[string]$p.ProcessName}
});
$a += @(Get-NetUDPEndpoint | Select-Object -First 100 | ForEach-Object {
  $p=Get-Process -Id $_.OwningProcess -ErrorAction SilentlyContinue;
  [pscustomobject]@{Proto='udp';Local="$($_.LocalAddress):$($_.LocalPort)";Remote='*';State='Listen';Pid=[int]$_.OwningProcess;Process=[string]$p.ProcessName}
});
[Console]::Out.Write((ConvertTo-Json -Compress -Depth 3 -InputObject @($a)))"#;
        util::ps(script).map(|o| parse_windows_conns_json(&o)).unwrap_or_default()
    }
    #[cfg(target_os = "linux")]
    {
        let (_, out) = util::run_status("ss", &["-tulpn"]);
        parse_ss(&out)
    }
    #[cfg(target_os = "macos")]
    {
        let (_, out) = util::run_status("lsof", &["-nP", "-i"]);
        parse_lsof_conns(&out)
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        Vec::new()
    }
}

pub fn diagnose() -> NetReport {
    let mut r = NetReport { time: chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string(), ..Default::default() };
    let (gw, dns) = gateway_and_dns();
    r.gateway = gw.clone();
    r.dns = dns.clone();
    r.checks.push(Check {
        name: "Default gateway".into(),
        ok: Some(gw.is_some()),
        detail: gw.clone().unwrap_or_else(|| "no default route found".into()),
    });
    if let Some(g) = &gw {
        let (ok, ms) = ping(g);
        r.checks.push(Check {
            name: "Gateway reachable".into(),
            ok: Some(ok),
            detail: if ok {
                match ms {
                    Some(ms) => format!("{g} replies in {ms:.0} ms"),
                    None => format!("{g} replies"),
                }
            } else {
                format!("{g} does not reply to ping")
            },
        });
    }
    r.checks.push(Check {
        name: "DNS servers".into(),
        ok: Some(!dns.is_empty()),
        detail: if dns.is_empty() { "none configured".into() } else { dns.join(", ") },
    });
    let (_, nsl) = util::run_status("nslookup", &["example.com"]);
    let dns_ok = dns_lookup_ok(&nsl);
    r.checks.push(Check {
        name: "DNS lookup".into(),
        ok: Some(dns_ok),
        detail: if dns_ok { "example.com resolves".into() } else { "example.com does not resolve".into() },
    });
    let addr: std::net::SocketAddr = "1.1.1.1:443".parse().unwrap();
    let t0 = Instant::now();
    let net = TcpStream::connect_timeout(&addr, Duration::from_secs(3)).is_ok();
    let ms = t0.elapsed().as_millis();
    r.checks.push(Check {
        name: "Internet".into(),
        ok: Some(net),
        detail: if net { format!("TCP to 1.1.1.1:443 ok ({ms} ms)") } else { "no TCP connection to 1.1.1.1:443".into() },
    });
    r.connections = connections();
    if r.connections.is_empty() {
        r.notes.push("No connection list available (ss / lsof / PowerShell returned nothing).".into());
    }
    if let Some(b) = load_baseline() {
        r.baseline_diff = compare(&b, &r);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ss_output_is_parsed_with_process_and_pid() {
        let out = "\
Netid State  Recv-Q Send-Q Local Address:Port Peer Address:Port Process
tcp   LISTEN 0      128    0.0.0.0:22         0.0.0.0:*         users:((\"sshd\",pid=812,fd=3))
tcp   ESTAB  0      0      10.0.0.2:50000     1.1.1.1:443       users:((\"curl\",pid=4321,fd=5))
udp   UNCONN 0      0      0.0.0.0:68         0.0.0.0:*         users:((\"dhclient\",pid=500,fd=6))
";
        let v = parse_ss(out);
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].proto, "tcp");
        assert_eq!(v[0].local, "0.0.0.0:22");
        assert_eq!(v[0].state, "LISTEN");
        assert_eq!(v[0].pid, Some(812));
        assert_eq!(v[0].process, "sshd");
        assert_eq!(v[1].remote, "1.1.1.1:443");
        assert_eq!(v[2].process, "dhclient");
        assert!(parse_ss("").is_empty());
    }

    #[test]
    fn lsof_output_parses_listening_and_established_sockets() {
        let out = "\
COMMAND   PID  USER   FD   TYPE DEVICE SIZE/OFF NODE NAME
firefox  1234 alice  42u  IPv4 0x1234      0t0  TCP 127.0.0.1:5000->1.2.3.4:443 (ESTABLISHED)
sshd      812  root   4u  IPv6 0x5678      0t0  TCP *:22 (LISTEN)
dhclient  500  root   6u  IPv4 0x9abc      0t0  UDP *:68
";
        let v = parse_lsof_conns(out);
        assert_eq!(v.len(), 3);
        assert_eq!(v[0].process, "firefox");
        assert_eq!(v[0].pid, Some(1234));
        assert_eq!(v[0].local, "127.0.0.1:5000");
        assert_eq!(v[0].remote, "1.2.3.4:443");
        assert_eq!(v[0].state, "ESTABLISHED");
        assert_eq!(v[1].state, "LISTEN");
        assert_eq!(v[1].proto, "tcp");
        assert_eq!(v[2].proto, "udp");
        assert!(parse_lsof_conns("").is_empty());
    }

    #[test]
    fn windows_connection_json_is_parsed() {
        let json = r#"[{"Proto":"tcp","Local":"0.0.0.0:135","Remote":"0.0.0.0:0","State":"Listen","Pid":880,"Process":"svchost"},{"Proto":"udp","Local":"0.0.0.0:5353","Remote":"*","State":"Listen","Pid":0,"Process":""}]"#;
        let v = parse_windows_conns_json(json);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].process, "svchost");
        assert_eq!(v[0].pid, Some(880));
        assert_eq!(v[1].pid, None, "pid 0 means unknown");
        let one = r#"{"Proto":"tcp","Local":"127.0.0.1:1","Remote":"*","State":"Listen","Pid":4,"Process":"System"}"#;
        assert_eq!(parse_windows_conns_json(one).len(), 1);
        assert!(parse_windows_conns_json("garbage").is_empty());
    }

    #[test]
    fn gateway_dns_and_ping_parsers() {
        assert_eq!(parse_linux_gateway("default via 192.168.1.1 dev wlan0 proto dhcp\n"), Some("192.168.1.1".into()));
        assert_eq!(parse_linux_gateway("default dev wlan0 scope link\n"), None);
        assert_eq!(parse_macos_gateway("   route to: default\ngateway: 10.0.0.1\n"), Some("10.0.0.1".into()));
        assert_eq!(parse_resolv_conf("# c\nnameserver 1.1.1.1\nnameserver 9.9.9.9\n"), vec!["1.1.1.1", "9.9.9.9"]);
        assert_eq!(
            parse_scutil_dns("nameserver[0] : 192.168.1.1\nnameserver[1] : 8.8.8.8\nnameserver[0] : 192.168.1.1\n"),
            vec!["192.168.1.1", "8.8.8.8"]
        );
        let (gw, dns) = parse_windows_netcfg("192.168.0.1\n192.168.0.1,1.1.1.1\n");
        assert_eq!(gw.as_deref(), Some("192.168.0.1"));
        assert_eq!(dns, vec!["192.168.0.1", "1.1.1.1"]);
        assert_eq!(parse_windows_netcfg("0.0.0.0\n\n").0, None);
    }

    #[test]
    fn dns_and_ping_output_checks() {
        assert!(dns_lookup_ok("Name: example.com\nAddress: 93.184.216.34\n"));
        assert!(dns_lookup_ok("Name: example.com\nAddresses: 2606:2800::1\n          93.184.216.34\n"));
        assert!(!dns_lookup_ok("** server can't find example.com: NXDOMAIN"));
        assert!(!dns_lookup_ok("connection timed out"));
        assert_eq!(parse_ping_ms("Reply from 1.1.1.1: bytes=32 time=12ms TTL=57"), Some(12.0));
        assert_eq!(parse_ping_ms("64 bytes from 1.1.1.1: icmp_seq=1 ttl=57 time=0.123 ms"), Some(0.123));
        assert_eq!(parse_ping_ms("Reply from 1.1.1.1: bytes=32 time<1ms TTL=128"), Some(1.0));
        assert_eq!(parse_ping_ms("Request timed out."), None);
    }

    #[test]
    fn baseline_compare_reports_state_changes() {
        let b = Baseline {
            time: "2026-12-31 10:00".into(),
            checks: vec![
                BaselineCheck { name: "DNS lookup".into(), ok: Some(false) },
                BaselineCheck { name: "Internet".into(), ok: Some(true) },
                BaselineCheck { name: "Default gateway".into(), ok: Some(true) },
            ],
            connections: 10,
            listening: 3,
        };
        let r = NetReport {
            checks: vec![
                Check { name: "DNS lookup".into(), ok: Some(true), detail: String::new() },
                Check { name: "Internet".into(), ok: Some(true), detail: String::new() },
                Check { name: "Default gateway".into(), ok: Some(true), detail: String::new() },
            ],
            connections: vec![Conn {
                proto: "tcp".into(),
                local: "x".into(),
                remote: "y".into(),
                state: "Listen".into(),
                pid: None,
                process: "a".into(),
            }],
            ..Default::default()
        };
        let d = compare(&b, &r);
        assert_eq!(d.iter().filter(|x| x.contains("DNS lookup: failed -> ok")).count(), 1);
        assert!(d.iter().any(|x| x.contains("Listening sockets: 3 -> 1 (-2)")));
        assert!(d.iter().any(|x| x.contains("Connections: 10 -> 1 (-9)")));
        assert!(d.iter().all(|x| !x.contains("Internet")));
    }
}
