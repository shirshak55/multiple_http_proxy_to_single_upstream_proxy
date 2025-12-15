mod config;
mod proxy;
mod logger;

use config::Config;
use proxy::ProxyServer;
use log::{info, error, warn};
use tokio::signal;
use tokio::time::{interval, Duration, Instant};
use std::collections::HashMap;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize logger
    logger::init_logger();
    
    // Load configuration
    let config = Config::load("config.toml")?;
    let (start_port, end_port) = config.get_port_range();
    
    info!("Proxy Cluster: ports {}-{} → upstream {}", start_port, end_port, config.upstream_proxy);
    
    // Spawn proxy servers
    let mut servers = HashMap::new();
    let mut proxy_handles = Vec::new();
    let mut failed_ports = Vec::new();
    
    for port in start_port..=end_port {
        let upstream = config.upstream_proxy.clone();
        let server = ProxyServer::new(port, upstream.clone());
        let stats = server.get_stats();
        
        let handle = tokio::spawn(async move {
            if let Err(e) = server.start().await {
                error!("Port {} failed: {}", port, e);
            }
        });
        
        // Brief delay to check if port binding succeeds
        tokio::time::sleep(Duration::from_millis(5)).await;
        
        if !handle.is_finished() {
            servers.insert(port, stats);
            proxy_handles.push(handle);
        } else {
            failed_ports.push(port);
        }
    }
    
    if !failed_ports.is_empty() {
        warn!("Failed to bind ports: {:?}", failed_ports);
    }
    
    info!("Active: {} proxies | Press Ctrl+C to shutdown", servers.len());
    
    // Stats reporting task
    let stats_handle = tokio::spawn(async move {
        let mut ticker = interval(Duration::from_secs(5));
        let mut active_ports: HashMap<u16, Instant> = HashMap::new();
        
        loop {
            ticker.tick().await;
            
            let now = Instant::now();
            let mut stats_lines = Vec::new();
            
            for (port, stats_lock) in &servers {
                let stats = stats_lock.read().await;
                
                // Check if port had activity in last minute
                if now.duration_since(stats.last_activity) < Duration::from_secs(60) {
                    if stats.connections > 0 {
                        stats_lines.push(format!(
                            "Port {} | Conns: {} | TX: {} KB | RX: {} KB",
                            port,
                            stats.connections,
                            stats.tx_bytes / 1024,
                            stats.rx_bytes / 1024
                        ));
                        active_ports.insert(*port, stats.last_activity);
                    }
                } else {
                    // Remove from active tracking if no activity for 1 min
                    active_ports.remove(port);
                }
            }
            
            if !stats_lines.is_empty() {
                for line in stats_lines {
                    info!("{}", line);
                }
            }
        }
    });
    
    // Wait for shutdown signal
    signal::ctrl_c().await?;
    info!("Shutdown signal received, terminating...");
    
    // Abort all tasks
    stats_handle.abort();
    for handle in proxy_handles {
        handle.abort();
    }
    
    std::process::exit(0);
}
