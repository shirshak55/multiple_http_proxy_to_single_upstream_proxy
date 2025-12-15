use log::error;
use std::sync::Arc;
use tokio::io;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::RwLock;
use tokio::time::Instant;

#[derive(Clone, Debug)]
pub struct PortStats {
    pub tx_bytes: u64,
    pub rx_bytes: u64,
    pub connections: u64,
    pub last_activity: Instant,
}

pub struct ProxyServer {
    port: u16,
    upstream_proxy: Arc<String>,
    stats: Arc<RwLock<PortStats>>,
}

impl ProxyServer {
    pub fn new(port: u16, upstream_proxy: String) -> Self {
        Self {
            port,
            upstream_proxy: Arc::new(upstream_proxy),
            stats: Arc::new(RwLock::new(PortStats {
                tx_bytes: 0,
                rx_bytes: 0,
                connections: 0,
                last_activity: Instant::now(),
            })),
        }
    }

    pub async fn start(&self) -> Result<(), Box<dyn std::error::Error>> {
        let addr = format!("0.0.0.0:{}", self.port);
        let listener = TcpListener::bind(&addr).await?;

        loop {
            match listener.accept().await {
                Ok((client_stream, _client_addr)) => {
                    let upstream_proxy = Arc::clone(&self.upstream_proxy);
                    let port = self.port;
                    let stats = Arc::clone(&self.stats);
                    
                    tokio::spawn(async move {
                        if let Err(e) = Self::handle_client(client_stream, upstream_proxy, port, stats).await {
                            error!("Port {} error: {}", port, e);
                        }
                    });
                }
                Err(e) => {
                    error!("Port {} accept failed: {}", self.port, e);
                }
            }
        }
    }

    async fn handle_client(
        mut client_stream: TcpStream,
        upstream_proxy: Arc<String>,
        port: u16,
        stats: Arc<RwLock<PortStats>>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        // Update connection count
        {
            let mut s = stats.write().await;
            s.connections += 1;
            s.last_activity = Instant::now();
        }
        
        // Connect to upstream proxy
        let mut upstream_stream = TcpStream::connect(upstream_proxy.as_str()).await?;

        // Bidirectional data transfer
        match io::copy_bidirectional(&mut client_stream, &mut upstream_stream).await {
            Ok((tx, rx)) => {
                let mut s = stats.write().await;
                s.tx_bytes += tx;
                s.rx_bytes += rx;
                s.last_activity = Instant::now();
            }
            Err(e) => {
                error!("Port {} transfer error: {}", port, e);
            }
        }
        
        Ok(())
    }

    pub fn get_stats(&self) -> Arc<RwLock<PortStats>> {
        Arc::clone(&self.stats)
    }
}
