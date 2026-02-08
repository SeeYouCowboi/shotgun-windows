//! ADB Transport layer for TCP communication
//!
//! This module handles the actual TCP communication with the Android device
//! through ADB reverse port forwarding.

use crate::{Error, Result};
use bytes::{Buf, BufMut, BytesMut};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, Mutex, RwLock};
use tracing::{debug, error, info, warn};

/// Message frame header size (4 bytes for length)
const HEADER_SIZE: usize = 4;

/// Maximum message size (16 MB)
const MAX_MESSAGE_SIZE: usize = 16 * 1024 * 1024;

/// ADB Transport handles TCP communication with the Android device
pub struct AdbTransport {
    listener: TcpListener,
    connection: RwLock<Option<Arc<Mutex<TcpStream>>>>,
    port: u16,
}

impl AdbTransport {
    /// Create a new transport listening on the specified port
    pub async fn new(port: u16) -> Result<Self> {
        let addr = format!("127.0.0.1:{}", port);
        let listener = TcpListener::bind(&addr)
            .await
            .map_err(|e| Error::ConnectionFailed(format!("Failed to bind to {}: {}", addr, e)))?;

        info!("ADB transport listening on {}", addr);

        Ok(Self {
            listener,
            connection: RwLock::new(None),
            port,
        })
    }

    /// Get the port this transport is listening on
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Wait for an incoming connection from the Android device
    pub async fn accept(&self) -> Result<()> {
        info!("Waiting for Android device connection...");

        let (stream, addr) = self
            .listener
            .accept()
            .await
            .map_err(|e| Error::ConnectionFailed(format!("Accept failed: {}", e)))?;

        info!("Android device connected from {}", addr);

        // Configure the socket for low latency
        stream
            .set_nodelay(true)
            .map_err(|e| Error::ConnectionFailed(format!("Failed to set TCP_NODELAY: {}", e)))?;

        let mut conn = self.connection.write().await;
        *conn = Some(Arc::new(Mutex::new(stream)));

        Ok(())
    }

    /// Check if there's an active connection
    pub async fn is_connected(&self) -> bool {
        self.connection.read().await.is_some()
    }

    /// Send a message (length-prefixed)
    pub async fn send(&self, data: &[u8]) -> Result<()> {
        let conn_lock = self.connection.read().await;
        let conn = conn_lock
            .as_ref()
            .ok_or_else(|| Error::ConnectionFailed("Not connected".to_string()))?;

        let mut stream = conn.lock().await;

        // Check message size
        if data.len() > MAX_MESSAGE_SIZE {
            return Err(Error::Protocol(format!(
                "Message too large: {} bytes (max {})",
                data.len(),
                MAX_MESSAGE_SIZE
            )));
        }

        // Create length-prefixed frame
        let mut frame = BytesMut::with_capacity(HEADER_SIZE + data.len());
        frame.put_u32(data.len() as u32);
        frame.put_slice(data);

        stream
            .write_all(&frame)
            .await
            .map_err(|e| Error::ConnectionFailed(format!("Send failed: {}", e)))?;

        stream
            .flush()
            .await
            .map_err(|e| Error::ConnectionFailed(format!("Flush failed: {}", e)))?;

        debug!("Sent {} bytes", data.len());
        Ok(())
    }

    /// Receive a message (length-prefixed)
    pub async fn recv(&self) -> Result<Vec<u8>> {
        let conn_lock = self.connection.read().await;
        let conn = conn_lock
            .as_ref()
            .ok_or_else(|| Error::ConnectionFailed("Not connected".to_string()))?;

        let mut stream = conn.lock().await;

        // Read length header
        let mut header = [0u8; HEADER_SIZE];
        stream
            .read_exact(&mut header)
            .await
            .map_err(|e| Error::ConnectionFailed(format!("Read header failed: {}", e)))?;

        let length = u32::from_be_bytes(header) as usize;

        // Validate length
        if length > MAX_MESSAGE_SIZE {
            return Err(Error::Protocol(format!(
                "Message too large: {} bytes (max {})",
                length, MAX_MESSAGE_SIZE
            )));
        }

        // Read message body
        let mut data = vec![0u8; length];
        stream
            .read_exact(&mut data)
            .await
            .map_err(|e| Error::ConnectionFailed(format!("Read body failed: {}", e)))?;

        debug!("Received {} bytes", length);
        Ok(data)
    }

    /// Close the connection
    pub async fn close(&self) {
        let mut conn = self.connection.write().await;
        if let Some(stream) = conn.take() {
            let mut s = stream.lock().await;
            let _ = s.shutdown().await;
            info!("Connection closed");
        }
    }
}

/// Channel-based message sender/receiver for easier async processing
pub struct TransportChannel {
    tx: mpsc::Sender<Vec<u8>>,
    rx: mpsc::Receiver<Vec<u8>>,
}

impl TransportChannel {
    /// Create a new transport channel pair
    pub fn new(buffer_size: usize) -> (Self, Self) {
        let (tx1, rx1) = mpsc::channel(buffer_size);
        let (tx2, rx2) = mpsc::channel(buffer_size);

        (
            Self { tx: tx1, rx: rx2 },
            Self { tx: tx2, rx: rx1 },
        )
    }

    /// Send a message through the channel
    pub async fn send(&self, data: Vec<u8>) -> Result<()> {
        self.tx
            .send(data)
            .await
            .map_err(|_| Error::ConnectionFailed("Channel closed".to_string()))
    }

    /// Receive a message from the channel
    pub async fn recv(&mut self) -> Option<Vec<u8>> {
        self.rx.recv().await
    }
}

/// Start the transport read/write loops
pub async fn run_transport_loops(
    transport: Arc<AdbTransport>,
    outgoing_rx: &mut mpsc::Receiver<Vec<u8>>,
    incoming_tx: mpsc::Sender<Vec<u8>>,
) -> Result<()> {
    // Spawn read task
    let transport_read = transport.clone();
    let read_task = tokio::spawn(async move {
        loop {
            match transport_read.recv().await {
                Ok(data) => {
                    if incoming_tx.send(data).await.is_err() {
                        break;
                    }
                }
                Err(e) => {
                    error!("Read error: {}", e);
                    break;
                }
            }
        }
    });

    // Write task in current context
    while let Some(data) = outgoing_rx.recv().await {
        if let Err(e) = transport.send(&data).await {
            error!("Write error: {}", e);
            break;
        }
    }

    read_task.abort();
    Ok(())
}
