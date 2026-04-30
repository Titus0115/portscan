use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::sync::Semaphore;
use tokio::time::timeout;

pub const MAX_CONCURRENT: usize = 50;
pub const TIMEOUT_MS: u64 = 200;

pub struct PortScanner {
    ip: IpAddr,
    start_port: u16,
    end_port: u16,
    max_concurrent: usize,
    timeout_ms: u64,
}

impl PortScanner {
    pub fn new(ip: IpAddr, start_port: u16, end_port: u16) -> Self {
        Self {
            ip,
            start_port,
            end_port,
            max_concurrent: MAX_CONCURRENT,
            timeout_ms: TIMEOUT_MS,
        }
    }

    pub fn with_concurrency(mut self, max_concurrent: usize) -> Self {
        self.max_concurrent = max_concurrent;
        self
    }

    pub fn with_timeout(mut self, timeout_ms: u64) -> Self {
        self.timeout_ms = timeout_ms;
        self
    }

    pub async fn scan(&self) -> Vec<u16> {
        let semaphore = Arc::new(Semaphore::new(self.max_concurrent));
        let mut tasks = Vec::new();

        for port in self.start_port..=self.end_port {
            let permit = semaphore.clone();
            let ip = self.ip;
            let timeout_ms = self.timeout_ms;
            
            let task = tokio::spawn(async move {
                let _permit = match permit.acquire().await {
                    Ok(p) => p,
                    Err(_) => return None,
                };
                
                scan_port_with_timeout(ip, port, timeout_ms).await.then_some(port)
            });
            tasks.push(task);
        }

        let mut open_ports = Vec::new();
        for task in tasks {
            match task.await {
                Ok(Some(port)) => open_ports.push(port),
                Ok(None) => continue,
                Err(e) => eprintln!("警告: 端口扫描任务失败: {}", e),
            }
        }

        open_ports.sort();
        open_ports
    }
}

async fn scan_port_with_timeout(ip: IpAddr, port: u16, timeout_ms: u64) -> bool {
    match timeout(
        Duration::from_millis(timeout_ms),
        TcpStream::connect((ip, port)),
    )
    .await
    {
        Ok(Ok(_)) => true,
        Ok(Err(_)) => false,
        Err(_) => false,
    }
}
