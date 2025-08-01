
use colored::Colorize;

use std::net::IpAddr;


#[derive(Debug, Default)]
pub struct Interface {
    pub name: String,
    pub description: Option<String>,
    pub physical_address: Option<String>,
    pub dhcp_enabled: Option<bool>,
    pub autoconfiguration_enabled: Option<bool>,
    pub media_state: Option<String>,
    pub connection_specific_dns_suffix: Option<String>,
    pub ipv4_addresses: Vec<IpAddr>,
    pub ipv6_addresses: Vec<IpAddr>,
    pub subnet_masks: Vec<IpAddr>,
    pub default_gateway: Vec<IpAddr>,
    pub dhcp_server: Vec<IpAddr>,
    pub dns_servers: Vec<IpAddr>,
    pub netbios_over_tcpip: Option<String>,
    pub lease_obtained: Option<String>,
    pub lease_expires: Option<String>,
    pub dhcpv6_iaid: Option<String>,
    pub dhcpv6_client_duid: Option<String>,
    
}
#[cfg(target_family = "unix")]
#[derive(Debug, Clone)]
struct Interface2 {
    index: usize,
    name: String,
    state: String,
    mtu: Option<usize>,
    mac: Option<String>,
    ips: Vec<String>,
    gateway: Option<String>,
    dns_servers: Vec<String>,
}

#[cfg(target_family = "unix")]
fn parse_linux_interfaces() -> anyhow::Result<Vec<Interface2>> {
    use std::process::Command;
    let output = Command::new("ip").arg("addr").output()?;
    let stdout = String::from_utf8_lossy(&output.stdout);

    let mut interfaces = Vec::new();
    let mut current: Option<Interface2> = None;

    for line in stdout.lines() {
        if line.contains(": ") && !line.starts_with(" ") {
            let parts: Vec<&str> = line.splitn(3, ':').collect();
            if parts.len() >= 2 {
                let index = parts[0].trim().parse::<usize>().unwrap_or(0);
                let name = parts[1].trim().to_string();
                let mtu = line.split("mtu").nth(1).and_then(|s| s.split_whitespace().next()).and_then(|mtu| mtu.parse().ok());
                let state = if let Some(pos) = line.find("state ") {
                    line[pos + 6..].split_whitespace().next().unwrap_or("").to_string()
                } else {
                    "".to_string()
                };
                current = Some(Interface2 {
                    index,
                    name,
                    state,
                    mtu,
                    mac: None,
                    ips: Vec::new(),
                    gateway: None,
                    dns_servers: Vec::new(),
                });
                interfaces.push(current.clone().unwrap());
            }
        } else if let Some(intf) = current.as_mut() {
            let line = line.trim();
            if line.starts_with("link/") {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if parts.len() >= 2 {
                    intf.mac = Some(parts[1].to_string());
                }
            } else if line.starts_with("inet ") || line.starts_with("inet6 ") {
                let parts: Vec<&str> = line.split_whitespace().collect();
                if !parts.is_empty() {
                    intf.ips.push(parts[1].to_string());
                }
            }
        }
    }
    use std::fs;
    
    let resolv = fs::read_to_string("/etc/resolv.conf").unwrap_or_default();
    let dns_servers: Vec<String> = resolv.lines()
        .filter_map(|line| {
            if line.starts_with("nameserver") {
                Some(line.split_whitespace().nth(1).unwrap_or("").to_string())
            } else {
                None
            }
        })
        .collect();
    
    let output = Command::new("ip").arg("route").output()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let default_gateway = stdout.lines()
        .find(|line| line.starts_with("default"))
        .and_then(|line| line.split_whitespace().nth(2))
        .map(|s| s.to_string());

    
    for iface in &mut interfaces {
        iface.dns_servers = dns_servers.clone();
        iface.gateway = default_gateway.clone();
    }

    Ok(interfaces)
}
impl Interface {
    pub fn print_pretty(&self) {
        
        println!("{}", format!("Interface: {}", self.name).bold().bright_blue().underline());

        if let Some(desc) = &self.description {
            println!("{}: {}", "Description".bold().yellow(), desc);
        }
        if let Some(mac) = &self.physical_address {
            println!("{}: {}", "MAC Address".bold().yellow(), mac);
        }
        if let Some(state) = &self.media_state {
            let state_colored = if state.to_lowercase().contains("disconnected") {
                state.red()
            } else {
                state.green()
            };
            println!("{}: {}", "Media State".bold().yellow(), state_colored);
        }
        if let Some(dhcp) = self.dhcp_enabled {
            println!("{}: {}", "DHCP Enabled".bold().yellow(), if dhcp { "Yes".green() } else { "No".red() });
        }
        if let Some(auto) = self.autoconfiguration_enabled {
            println!("{}: {}", "Autoconfiguration Enabled".bold().yellow(), if auto { "Yes".green() } else { "No".red() });
        }
        if let Some(dns_suffix) = &self.connection_specific_dns_suffix {
            if !dns_suffix.is_empty() {
                println!("{}: {}", "DNS Suffix".bold().yellow(), dns_suffix);
            }
        }
        if !self.ipv4_addresses.is_empty() {
            println!("{}", "IPv4 Addresses:".bold().yellow());
            for ip in &self.ipv4_addresses {
                println!("  {}", ip.to_string().cyan());
            }
        }
        if !self.subnet_masks.is_empty() {
            println!("{}", "Subnet Masks:".bold().yellow());
            for mask in &self.subnet_masks {
                println!("  {}", mask.to_string().cyan());
            }
        }
        if !self.ipv6_addresses.is_empty() {
            println!("{}", "IPv6 Addresses:".bold().yellow());
            for ip in &self.ipv6_addresses {
                println!("  {}", ip.to_string().magenta());
            }
        }
        if !self.default_gateway.is_empty() {
            println!("{}", "Default Gateways:".bold().yellow());
            for gw in &self.default_gateway {
                println!("  {}", gw.to_string().bright_green());
            }
        }
        if !self.dhcp_server.is_empty() {
            println!("{}", "DHCP Servers:".bold().yellow());
            for dhcp in &self.dhcp_server {
                println!("  {}", dhcp.to_string().bright_cyan());
            }
        }
        if !self.dns_servers.is_empty() {
            println!("{}", "DNS Servers:".bold().yellow());
            for dns in &self.dns_servers {
                println!("  {}", dns.to_string().bright_magenta());
            }
        }
        if let Some(netbios) = &self.netbios_over_tcpip {
            println!("{}: {}", "NetBIOS over Tcpip".bold().yellow(), netbios);
        }
        if let Some(lease_obtained) = &self.lease_obtained {
            println!("{}: {}", "Lease Obtained".bold().yellow(), lease_obtained);
        }
        if let Some(lease_expires) = &self.lease_expires {
            println!("{}: {}", "Lease Expires".bold().yellow(), lease_expires);
        }
        if let Some(iaid) = &self.dhcpv6_iaid {
            println!("{}: {}", "DHCPv6 IAID".bold().yellow(), iaid);
        }
        if let Some(duid) = &self.dhcpv6_client_duid {
            println!("{}: {}", "DHCPv6 Client DUID".bold().yellow(), duid);
        }

        println!("{}", "-".repeat(60).dimmed());
    }
}
    
#[cfg(target_family = "unix")]
impl Interface2 {
    pub fn print_pretty(&self) {
        println!("{}", format!("Interface: {}", self.name).bold().bright_blue().underline());

        if let index = self.index {
            println!("{}: {}", "Index".bold().yellow(), index);
        }

        if let state = &self.state {
            let state_colored = match state.to_uppercase().as_str() {
                "UP" => state.green(),
                "DOWN" => state.red(),
                _ => state.dimmed(),
            };
            println!("{}: {}", "State".bold().yellow(), state_colored);
        }

        if let Some(mtu) = self.mtu {
            let mtu_colored = if mtu >= 1500 {
                mtu.to_string().cyan()
            } else {
                mtu.to_string().red()
            };
            println!("{}: {}", "MTU".bold().yellow(), mtu_colored);
        }

        if let Some(gateway) = &self.gateway {
            println!("{}: {}", "Gateway".bold().yellow(), gateway.bright_green());
        }

        if !self.dns_servers.is_empty() {
            println!("{}", "DNS Servers:".bold().yellow());
            for dns in &self.dns_servers {
                println!("  {}", dns.bright_magenta());
            }
        }

        println!("{}", "-".repeat(50).dimmed());
    }
}


fn parse_ipconfig_all(output: &str) -> Vec<Interface> {
    use regex::Regex;
    

    let re_iface = Regex::new(r"^(Ethernet adapter|Wireless LAN adapter|Unknown adapter|Bluetooth adapter)[^\r\n]*:\s*$").unwrap();
    
    let re_kv = Regex::new(r"^\s*([^\:]+?)\s*(?:\. ?)+:\s*(.*)$").unwrap();


    let mut interfaces = Vec::new();
    let mut current_iface: Option<Interface> = None;
    let mut last_key = String::new();

    for line in output.lines() {
        let line = line.trim_end();

        if line.is_empty() {
            continue;
        }

        if re_iface.is_match(line) {
            if let Some(iface) = current_iface.take() {
                interfaces.push(iface);
            }
            current_iface = Some(Interface {
                name: line.trim_end_matches(':').to_string(),
                ..Default::default()
            });
            last_key.clear();
            continue;
        }

        if let Some(caps) = re_kv.captures(line) {
            if let Some(iface) = current_iface.as_mut() {
                let key = caps[1].trim();
                let value = caps[2].trim();

                last_key = key.to_string();

                match key {
                    "Description" => iface.description = Some(value.to_string()),
                    "Physical Address" => iface.physical_address = Some(value.to_string()),
                    "DHCP Enabled" => iface.dhcp_enabled = Some(value.eq_ignore_ascii_case("Yes")),
                    "Autoconfiguration Enabled" => iface.autoconfiguration_enabled = Some(value.eq_ignore_ascii_case("Yes")),
                    "Media State" => iface.media_state = Some(value.to_string()),
                    "Connection-specific DNS Suffix" => iface.connection_specific_dns_suffix = Some(value.to_string()),

                    "IPv4 Address" => {
                        let ip_str = value.trim_end_matches("(Preferred)").trim();
                        if let Ok(ip) = ip_str.parse() {
                            iface.ipv4_addresses.push(ip);
                        }
                    }

                    "Subnet Mask" => {
                        if let Ok(mask) = value.parse() {
                            iface.subnet_masks.push(mask);
                        }
                    }

                    "Default Gateway" => {
                        if !value.is_empty() {
                            if let Ok(gw) = value.parse() {
                                iface.default_gateway.push(gw);
                            }
                        }
                    }

                    "DHCP Server" => {
                        if !value.is_empty() {
                            if let Ok(srv) = value.parse() {
                                iface.dhcp_server.push(srv);
                            }
                        }
                    }

                    "DNS Servers" => {
                        if !value.is_empty() {
                            if let Ok(dns) = value.parse() {
                                iface.dns_servers.push(dns);
                            }
                        }
                    }

                    "NetBIOS over Tcpip" => {
                        iface.netbios_over_tcpip = Some(value.to_string());
                    }

                    "Lease Obtained" => {
                        iface.lease_obtained = Some(value.to_string());
                    }

                    "Lease Expires" => {
                        iface.lease_expires = Some(value.to_string());
                    }

                    "DHCPv6 IAID" => {
                        iface.dhcpv6_iaid = Some(value.to_string());
                    }

                    "DHCPv6 Client DUID" => {
                        iface.dhcpv6_client_duid = Some(value.to_string());
                    }

                    "Link-local IPv6 Address" => {
                        let ip_part = value.split('(').next().unwrap_or("").trim();
                        let ip_clean = ip_part.split('%').next().unwrap_or("").trim();
                        if let Ok(ip) = ip_clean.parse() {
                            iface.ipv6_addresses.push(ip);
                        }
                    }

                    _ => {}
                }
            }
        } else if let Some(iface) = current_iface.as_mut() {
            let val = line.trim();
            if !val.is_empty() {
                match last_key.as_str() {
                    "DNS Servers" => {
                        if let Ok(ip) = val.parse() {
                            iface.dns_servers.push(ip);
                        }
                    }
                    "Default Gateway" => {
                        if let Ok(ip) = val.parse() {
                            iface.default_gateway.push(ip);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    if let Some(iface) = current_iface {
        interfaces.push(iface);
    }
    interfaces
}
pub fn ifconfig_command(_args: Vec<String>) -> anyhow::Result<()> {
    #[cfg(target_family = "windows")]
    let output = std::process::Command::new("ipconfig")
        .arg("/all")
        .output()?;
    #[cfg(target_family = "windows")]
    let output_str = String::from_utf8_lossy(&output.stdout);
    #[cfg(target_family = "windows")]
    let interfaces = parse_ipconfig_all(&output_str);
    
    #[cfg(target_family = "windows")]
    for iface in interfaces {
        iface.print_pretty();
    }


    #[cfg(target_family = "unix")]
    let interfaces = parse_linux_interfaces()?;
    #[cfg(target_family = "unix")]
    for iface in interfaces {
        iface.print_pretty();
    }
    
    Ok(())
}