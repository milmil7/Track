use sysinfo::PidExt;
use get_if_addrs::get_if_addrs;
use std::collections::HashMap;
use std::net::IpAddr;
use std::process::Command;
use sysinfo::{Pid, ProcessExt, System, SystemExt, UserExt};
use colored::Colorize;
use crossterm::style::Stylize;
use netstat2::{get_sockets_info, AddressFamilyFlags, ProtocolFlags, ProtocolSocketInfo};

#[derive(Default)]
struct NetstatFilter {
    proto: Option<String>,          
    state: Option<String>,          
    local_port: Option<u16>,
    remote_port: Option<u16>,
    pid: Option<u32>,
    process_name: Option<String>,
}

fn format_socket_address(ip: &IpAddr, port: u16) -> String {
    match ip {
        IpAddr::V4(addr) => format!("{}:{}", addr, port),
        IpAddr::V6(addr) => format!("[{}]:{}", addr, port),
    }
}

fn matches_filter(
    info: &netstat2::SocketInfo,
    system: &System,
    filter: &NetstatFilter,
) -> bool {
    
    if let Some(proto_filter) = &filter.proto {
        let proto_name = match &info.protocol_socket_info {
            ProtocolSocketInfo::Tcp(_) => "TCP",
            ProtocolSocketInfo::Udp(_) => "UDP",
        };
        if proto_name != proto_filter {
            return false;
        }
    }

    
    if let Some(state_filter) = &filter.state {
        if let ProtocolSocketInfo::Tcp(tcp_info) = &info.protocol_socket_info {
            let state_str = format!("{:?}", tcp_info.state).to_uppercase();
            if state_str != *state_filter {
                return false;
            }
        } else {
            
            return false;
        }
    }

    
    if let Some(local_port_filter) = filter.local_port {
        let local_port = match &info.protocol_socket_info {
            ProtocolSocketInfo::Tcp(tcp_info) => tcp_info.local_port,
            ProtocolSocketInfo::Udp(udp_info) => udp_info.local_port,
        };
        if local_port != local_port_filter {
            return false;
        }
    }

    
    if let Some(remote_port_filter) = filter.remote_port {
        let remote_port = match &info.protocol_socket_info {
            ProtocolSocketInfo::Tcp(tcp_info) => tcp_info.remote_port,
            ProtocolSocketInfo::Udp(_) => 0, 
        };
        if remote_port != remote_port_filter {
            return false;
        }
    }

    
    if let Some(pid_filter) = filter.pid {
        if !info.associated_pids.contains(&pid_filter) {
            return false;
        }
    }

    
    if let Some(proc_name_filter) = &filter.process_name {
        let mut matched = false;
        for &pid in &info.associated_pids {
            if let Some(proc) = system.process(Pid::from_u32(pid)) {
                if proc.name().to_lowercase().contains(proc_name_filter) {
                    matched = true;
                    break;
                }
            }
        }
        if !matched {
            return false;
        }
    }

    true
}

fn parse_filters(args: &[String]) -> NetstatFilter {
    let mut filter = NetstatFilter::default();

    let mut iter = args.iter();
    while let Some(key) = iter.next() {
        if let Some(value) = iter.next() {
            match key.as_str() {
                "proto" => filter.proto = Some(value[1..].to_uppercase()),
                "state" => filter.state = Some(value[1..].to_uppercase()),
                "local_port" => {
                    if let Ok(port) = value[1..].parse() {
                        filter.local_port = Some(port);
                    }
                }
                "remote_port" => {
                    if let Ok(port) = value[1..].parse() {
                        filter.remote_port = Some(port);
                    }
                }
                "pid" => {
                    if let Ok(pid) = value[1..].parse() {
                        filter.pid = Some(pid);
                    }
                }
                "process_name" => {
                    filter.process_name = Some(value[1..].to_lowercase());
                }
                _ => {
                    
                }
            }
        } else {
            eprintln!("Warning: key '{}' has no value", key);
        }
    }

    filter
}

fn print_network_summary(sockets: &[netstat2::SocketInfo]) {
    let mut tcp_count = 0;
    let mut udp_count = 0;
    let mut tcp_states_count: HashMap<String, usize> = HashMap::new();

    for info in sockets {
        match &info.protocol_socket_info {
            ProtocolSocketInfo::Tcp(tcp_info) => {
                tcp_count += 1;
                let state = format!("{:?}", tcp_info.state);
                *tcp_states_count.entry(state).or_insert(0) += 1;
            }
            ProtocolSocketInfo::Udp(_) => {
                udp_count += 1;
            }
        }
    }

    println!("{}", colored::Colorize::on_bright_red("Network Summary:").black());
    println!("Total TCP connections: {}", tcp_count);
    println!("Total UDP connections: {}", udp_count);
    println!("TCP connections by state:");
    for (state, count) in tcp_states_count {
        println!("  {}: {}", state, count);
    }
    println!();
}

fn print_network_interfaces() -> anyhow::Result<()> {
    let interfaces = get_if_addrs()?;

    println!("{}", format!("{:<20} {:<40}", "Interface", "IP Addresses").on_green().black());

    let mut map: HashMap<String, Vec<String>> = HashMap::new();

    for iface in interfaces {
        let entry = map.entry(iface.name).or_default();
        entry.push(iface.addr.ip().to_string());
    }

    for (name, ips) in map {
        println!("{:<20} {:<40}", name, ips.join(", "));
    }

    Ok(())
}

fn print_routing_table() {
    println!("{}", "Routes:".on_bright_blue().black());
    #[cfg(target_os = "windows")]
    {
        let output = Command::new("route")
            .arg("print")
            .output()
            .expect("Failed to execute route print command");
        let stdout = String::from_utf8_lossy(&output.stdout);
        println!("Routing Table:");
        println!("{}", stdout);
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        let output = Command::new("ip")
            .arg("route")
            .output();

        match output {
            Ok(output) if output.status.success() => {
                let stdout = String::from_utf8_lossy(&output.stdout);
                println!("Routing Table:");
                println!("{}", stdout);
            }
            _ => {
                let output = Command::new("netstat")
                    .arg("-rn")
                    .output()
                    .expect("Failed to execute netstat -rn command");
                let stdout = String::from_utf8_lossy(&output.stdout);
                println!("Routing Table:");
                println!("{}", stdout);
            }
        }
    }
}

pub fn netstat_command(args: Vec<String>) {

    let filter = parse_filters(&args);
    let af_flags = AddressFamilyFlags::IPV4 | AddressFamilyFlags::IPV6;
    let proto_flags = ProtocolFlags::TCP | ProtocolFlags::UDP;

    let mut system = System::new_all();
    system.refresh_all();

    match get_sockets_info(af_flags, proto_flags) {
        Ok(sockets) => {
            if args.iter().any(|arg| arg == "--summery") {
                print_network_summary(&sockets);
            }

            println!(
                "{}",
                format!(
                    "{:<6} {:<4} {:<25} {:<25} {:<12} {:<15} {:<30} {:<15}",
                    "Proto", "IPVer", "Local Address", "Remote Address", "State", "PIDs", "Process Name(s)", "User(s)"
                )
                    .on_bright_cyan()
                    .black()
            );

            for info in sockets {
                if !matches_filter(&info, &system, &filter) {
                    continue;
                }
                let pids = &info.associated_pids;

                let mut proc_names = Vec::new();
                let mut proc_users = Vec::new();

                for &pid in pids {
                    if let Some(proc) = system.process(Pid::from_u32(pid)) {
                        proc_names.push(proc.name().to_string());

                        let user_name = if let Some(uid) = proc.user_id() {
                            system.users()
                                .iter()
                                .find(|user| user.id() == uid)
                                .map(|user| user.name().to_string())
                                .unwrap_or_else(|| "-".to_string())
                        } else {
                            "-".to_string()
                        };

                        proc_users.push(user_name);
                    } else {
                        proc_names.push("-".to_string());
                        proc_users.push("-".to_string());
                    }
                }

                let pid_str = if pids.is_empty() {
                    "-".to_string()
                } else {
                    pids.iter().map(|pid| pid.to_string()).collect::<Vec<_>>().join(",")
                };

                let proc_name_str = if proc_names.is_empty() {
                    "-".to_string()
                } else {
                    proc_names.join(", ")
                };

                let proc_user_str = if proc_users.is_empty() {
                    "-".to_string()
                } else {
                    proc_users.join(", ")
                };

                match &info.protocol_socket_info {
                    ProtocolSocketInfo::Tcp(tcp_info) => {
                        let local = format_socket_address(&tcp_info.local_addr, tcp_info.local_port);
                        let remote = format_socket_address(&tcp_info.remote_addr, tcp_info.remote_port);
                        let ip_version = match tcp_info.local_addr {
                            IpAddr::V4(_) => "IPv4",
                            IpAddr::V6(_) => "IPv6",
                        };
                        println!(
                            "{:<6} {:<4} {:<25} {:<25} {:<12} {:<15} {:<30} {:<15}",
                            "TCP",
                            ip_version,
                            local,
                            remote,
                            format!("{:?}", tcp_info.state),
                            pid_str,
                            proc_name_str,
                            proc_user_str
                        );
                    }
                    ProtocolSocketInfo::Udp(udp_info) => {
                        let local = format_socket_address(&udp_info.local_addr, udp_info.local_port);
                        let ip_version = match udp_info.local_addr {
                            IpAddr::V4(_) => "IPv4",
                            IpAddr::V6(_) => "IPv6",
                        };
                        println!(
                            "{:<6} {:<4} {:<25} {:<25} {:<12} {:<15} {:<30} {:<15}",
                            "UDP",
                            ip_version,
                            local,
                            "-",
                            "-",
                            pid_str,
                            proc_name_str,
                            proc_user_str
                        );
                    }
                }
            }
        }
        Err(e) => eprintln!("Error getting socket info: {}", e),
    }

    if args.iter().any(|a| a == "--interface") {
        if let Err(e) = print_network_interfaces() {
            eprintln!("Error: {}", e);
        }
    }
    if args.iter().any(|a| a == "--route") {
        print_routing_table();
    }
}