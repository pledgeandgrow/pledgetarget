use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

#[allow(dead_code)]
pub struct TorController {
    control_addr: String,
}

impl TorController {
    #[allow(dead_code)]
    pub fn new(control_addr: &str) -> Self {
        Self {
            control_addr: control_addr.to_string(),
        }
    }

    #[allow(dead_code)]
    pub fn rotate_circuit(&self) -> anyhow::Result<()> {
        let mut stream = TcpStream::connect(&self.control_addr)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        stream.set_write_timeout(Some(Duration::from_secs(5)))?;

        stream.write_all(b"AUTHENTICATE \"\"\r\n")?;
        let mut response = vec![0u8; 1024];
        let n = stream.read(&mut response)?;
        let response_str = String::from_utf8_lossy(&response[..n]);

        if !response_str.starts_with("250") {
            anyhow::bail!("Tor authentication failed: {}", response_str.trim());
        }

        stream.write_all(b"SIGNAL NEWNYM\r\n")?;
        let n = stream.read(&mut response)?;
        let response_str = String::from_utf8_lossy(&response[..n]);

        if !response_str.starts_with("250") {
            anyhow::bail!("Tor circuit rotation failed: {}", response_str.trim());
        }

        Ok(())
    }
}
