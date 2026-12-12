//! The bounded client Hello is the only frame the gateway rewrites.
//! The client and server keep their revision, compression and block framing.
use std::io;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
pub struct Hello {
    pub client: String,
    pub version: [u64; 3],
    pub database: String,
    pub user: String,
    pub password: String,
}
fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid ClickHouse Hello")
}
async fn number(input: &mut (impl AsyncRead + Unpin)) -> io::Result<u64> {
    let mut n = 0;
    for shift in (0..63).step_by(7) {
        let b = input.read_u8().await?;
        n |= u64::from(b & 127) << shift;
        if b < 128 {
            return Ok(n);
        }
    }
    Err(invalid())
}
fn encode(mut n: u64, buf: &mut Vec<u8>) {
    while n >= 128 {
        buf.push(n as u8 | 128);
        n >>= 7
    }
    buf.push(n as u8);
}
async fn string(input: &mut (impl AsyncRead + Unpin)) -> io::Result<String> {
    let n = number(input).await?;
    if n > 16384 {
        return Err(invalid());
    }
    let mut b = vec![0; n as usize];
    input.read_exact(&mut b).await?;
    String::from_utf8(b).map_err(|_| invalid())
}
fn push(s: &str, buf: &mut Vec<u8>) {
    encode(s.len() as u64, buf);
    buf.extend_from_slice(s.as_bytes());
}
impl Hello {
    pub async fn read(input: &mut (impl AsyncRead + Unpin)) -> io::Result<Self> {
        if number(input).await? != 0 {
            return Err(invalid());
        }
        Ok(Self {
            client: string(input).await?,
            version: [
                number(input).await?,
                number(input).await?,
                number(input).await?,
            ],
            database: string(input).await?,
            user: string(input).await?,
            password: string(input).await?,
        })
    }
    pub async fn send(
        &self,
        out: &mut (impl AsyncWrite + Unpin),
        database: &str,
        user: &str,
        password: &str,
    ) -> io::Result<()> {
        let mut buf = vec![0];
        push(&self.client, &mut buf);
        for n in self.version {
            encode(n, &mut buf)
        }
        for s in [database, user, password] {
            push(s, &mut buf)
        }
        out.write_all(&buf).await?;
        out.flush().await
    }
}
