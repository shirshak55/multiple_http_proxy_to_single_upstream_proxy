use serde::Deserialize;
use std::fs;
use std::path::Path;

#[derive(Debug, Deserialize, Clone)]
pub struct Config {
    pub starting_port: u16,
    pub total_proxies: u16,
    pub upstream_proxy: String,
}

impl Config {
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self, Box<dyn std::error::Error>> {
        let content = fs::read_to_string(path)?;
        let config: Config = toml::from_str(&content)?;
        
        // Validate configuration
        if config.total_proxies == 0 {
            return Err("total_proxies must be greater than 0".into());
        }
        
        if config.upstream_proxy.is_empty() {
            return Err("upstream_proxy cannot be empty".into());
        }
        
        Ok(config)
    }
    
    pub fn get_port_range(&self) -> (u16, u16) {
        let start = self.starting_port;
        let end = self.starting_port + self.total_proxies - 1;
        (start, end)
    }
}
