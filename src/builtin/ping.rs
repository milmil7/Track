use std::net::IpAddr;
use std::time::Duration;
use colored::Colorize;
use crossterm::style::Stylize;
use url::Url;
use surge_ping::{Client, Config, ICMP};
use tokio::time::{sleep, timeout};
use regex::Regex;

pub fn ping_command(args: Vec<String>) {
    let rt = tokio::runtime::Runtime::new().unwrap();

    rt.block_on(async {
        if args.is_empty() {
            println!("{}", "Usage: ping <host> [count] [timeout_seconds]".bright_blue());
            return;
        }

        let mut host = args[0].clone();
        if host.starts_with('"') {
            host.remove(0);
        }
        if host.ends_with('"') {
            host.pop();
        }

        if host.starts_with("https://") || host.starts_with("http://") {
            let url = match Url::parse(&host) {
                Ok(u) => u,
                Err(e) => {
                    println!("{}", format!("Invalid URL: {}", e).bright_red());
                    return;
                }
            };
            host = match url.host_str() {
                Some(h) => h.to_string(),
                None => {
                    println!("{}", "No host in URL".to_string().bright_red());
                    return;
                }
            };
        }

        let re = Regex::new(r":\d+$").unwrap();
        if !re.is_match(&host) {
            host = format!("{}:0", host);
        }

        let ip_addr: IpAddr = match tokio::net::lookup_host(&host).await {
            Ok(mut iter) => {
                if let Some(addr) = iter.next() {
                    addr.ip()
                } else {
                    println!("{}", "No IP address found for host".to_string().bright_red());
                    return;
                }
            }
            Err(e) => {
                println!("{}", format!("Could not resolve host: {}", e).bright_red());
                return;
            }
        };

        let count = args.get(1)
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(4);

        let timeout_secs = args.get(2)
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(2);

        let kind = if ip_addr.is_ipv4() {
            ICMP::V4
        } else {
            ICMP::V6
        };

        let config = Config {
            kind,
            ..Config::default()
        };

        let client = match Client::new(&config) {
            Ok(c) => c,
            Err(e) => {
                println!("{}", format!("Failed to create ping client: {}", e).bright_red());

                return;
            }
        };

        let mut pinger = client.pinger(ip_addr).await;

        for seq in 0..count {
            let ping_fut = pinger.ping(seq as u16);
            match timeout(Duration::from_secs(timeout_secs), ping_fut).await {
                Ok(Ok((_packet, duration))) => {
                    let c_ip = format!(" {} ",ip_addr.to_string()).on_yellow().white();
                    let c_duration = format!(" {} ",duration.as_millis().to_string()).on_yellow().white();
                    print!("{}",format!("Reply from {}", c_ip ).bright_blue());
                    print!("{}",format!(": time={}", c_duration).bright_blue());
                    print!("{}", " ms".bright_blue());
                    println!("");
                }
                Ok(Err(e)) => {
                    println!("{}", format!(
                        "Ping error: {}"
                        , e).bright_red());
                }
                Err(_) => {
                    println!("{}", "Request timed out".to_string().bright_red());
                }
            }
            sleep(Duration::from_secs(1)).await;
        }
    });
}