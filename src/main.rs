use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::sync::Semaphore;
use tokio::time::timeout;

const MAX_CONCURRENT: usize = 50;
const TIMEOUT_MS: u64 = 200;

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.len() != 3 {
        eprintln!("用法: {} <IP或主机名> <端口范围>", args[0]);
        eprintln!("示例: {} 192.168.1.1 1-1000", args[0]);
        std::process::exit(1);
    }

    let target = &args[1];
    let port_range = &args[2];

    let ip: IpAddr = match target.parse() {
        Ok(ip) => ip,
        Err(_) => {
            eprintln!("错误: 无法解析 '{}' 为有效的 IP 地址", target);
            std::process::exit(1);
        }
    };

    let ports: Vec<u16> = match parse_port_range(port_range) {
        Ok(ports) => ports,
        Err(e) => {
            eprintln!("错误: {}", e);
            std::process::exit(1);
        }
    };

    println!("正在扫描 {} 的端口 {}...", ip, port_range);
    println!("并发限制: {} 个连接，超时: {} 毫秒", MAX_CONCURRENT, TIMEOUT_MS);
    println!("--------------------------------");

    let semaphore = Arc::new(Semaphore::new(MAX_CONCURRENT));
    let mut open_ports = Vec::new();
    let mut tasks = Vec::new();

    for port in ports {
        let permit = semaphore.clone();
        let task = tokio::spawn(async move {
            let _permit = match permit.acquire().await {
                Ok(p) => p,
                Err(_) => return None,
            };
            
            scan_port(ip, port).await.then_some(port)
        });
        tasks.push(task);
    }

    for task in tasks {
        match task.await {
            Ok(Some(port)) => open_ports.push(port),
            Ok(None) => continue,
            Err(e) => eprintln!("警告: 任务执行失败: {}", e),
        }
    }

    open_ports.sort();

    println!("--------------------------------");
    println!("扫描完成！");

    if open_ports.is_empty() {
        println!("在指定范围内没有发现开放的端口");
    } else {
        println!("发现 {} 个开放端口:", open_ports.len());
        for port in open_ports {
            println!("  端口 {}: 开放", port);
        }
    }
}

async fn scan_port(ip: IpAddr, port: u16) -> bool {
    match timeout(
        Duration::from_millis(TIMEOUT_MS),
        TcpStream::connect((ip, port)),
    )
    .await
    {
        Ok(Ok(_)) => true,
        Ok(Err(_)) => false,
        Err(_) => false,
    }
}

fn parse_port_range(range: &str) -> Result<Vec<u16>, String> {
    let parts: Vec<&str> = range.split('-').collect();

    if parts.len() != 2 {
        return Err(format!("无效的端口范围格式: '{}', 应为 '开始-结束' 格式", range));
    }

    let start: u16 = match parts[0].parse() {
        Ok(n) if n > 0 => n,
        _ => return Err(format!("无效的起始端口: '{}'", parts[0])),
    };

    let end: u16 = match parts[1].parse() {
        Ok(n) if n >= start => n,
        _ => return Err(format!("无效的结束端口: '{}'", parts[1])),
    };

    Ok((start..=end).collect())
}
