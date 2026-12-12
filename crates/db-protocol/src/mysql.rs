//! Protocol 4.1 handshake. No compression, local infile, capability-dependent
//! result terminators, or multiple statements on the wire.
use sha1::{Digest, Sha1};
use std::io::{self, Error, ErrorKind};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

pub const SSL: u32 = 0x800;
pub const DATABASE: u32 = 8;
pub const PLUGIN: u32 = 0x80000;
pub const SECURE: u32 = 0x8000;
pub const V41: u32 = 0x200;
pub const ATTRS: u32 = 0x100000;
pub const FLAGS: u32 = 1 | 4 | DATABASE | V41 | 0x2000 | SECURE | PLUGIN | ATTRS;
const NATIVE: &[u8] = b"mysql_native_password\0";
pub fn invalid() -> Error {
    Error::new(ErrorKind::InvalidData, "unsupported MySQL handshake")
}

pub async fn read<S: AsyncRead + Unpin + ?Sized>(s: &mut S, seq: u8) -> io::Result<Vec<u8>> {
    let h = s.read_u32_le().await?;
    let len = (h & 0xffffff) as usize;
    if (h >> 24) as u8 != seq || len == 0 || len > 65536 {
        return Err(invalid());
    }
    let mut bytes = vec![0; len];
    s.read_exact(&mut bytes).await?;
    Ok(bytes)
}
pub async fn send<S: AsyncWrite + Unpin + ?Sized>(
    s: &mut S,
    seq: u8,
    body: &[u8],
) -> io::Result<()> {
    if body.len() > 65536 {
        return Err(invalid());
    }
    s.write_u32_le(body.len() as u32 | ((seq as u32) << 24))
        .await?;
    s.write_all(body).await?;
    s.flush().await
}
pub fn greeting(salt: &[u8; 20], tls: bool) -> Vec<u8> {
    let flags = FLAGS | if tls { SSL } else { 0 };
    let mut p = b"\x0a8.0.36-pgate\0".to_vec();
    p.extend(&salt[..4]);
    p.extend(&salt[..8]);
    p.push(0);
    p.extend((flags as u16).to_le_bytes());
    p.extend([45, 2, 0]);
    p.extend(((flags >> 16) as u16).to_le_bytes());
    p.push(21);
    p.extend([0; 10]);
    p.extend(&salt[8..]);
    p.push(0);
    p.extend(NATIVE);
    p
}

fn take<'a>(input: &mut &'a [u8], n: usize) -> io::Result<&'a [u8]> {
    let (a, b) = input.split_at_checked(n).ok_or_else(invalid)?;
    *input = b;
    Ok(a)
}
fn string<'a>(input: &mut &'a [u8]) -> io::Result<&'a str> {
    let n = input.iter().position(|b| *b == 0).ok_or_else(invalid)?;
    std::str::from_utf8(&take(input, n + 1)?[..n]).map_err(|_| invalid())
}
pub fn server(mut p: &[u8]) -> io::Result<(u32, Vec<u8>)> {
    if take(&mut p, 1)? != [10] {
        return Err(invalid());
    }
    string(&mut p)?;
    take(&mut p, 4)?;
    let mut salt = take(&mut p, 8)?.to_vec();
    let meta = take(&mut p, 19)?;
    let flags = u32::from_le_bytes([meta[1], meta[2], meta[6], meta[7]]);
    salt.extend(take(&mut p, 12)?);
    if flags & (V41 | SECURE) != (V41 | SECURE) {
        return Err(invalid());
    }
    if flags & PLUGIN != 0 && p.len() > 1 && !p[1..].starts_with(b"mysql_native_password") {
        return Err(invalid());
    }
    Ok((flags, salt))
}
pub struct Login<'a> {
    pub user: &'a str,
    pub db: &'a str,
    pub response: &'a [u8],
    pub charset: u8,
    pub app: Option<&'a str>,
}
pub fn flags(p: &[u8]) -> io::Result<u32> {
    Ok(u32::from_le_bytes(
        p.get(..4)
            .ok_or_else(invalid)?
            .try_into()
            .map_err(|_| invalid())?,
    ))
}
fn len(p: &mut &[u8]) -> io::Result<usize> {
    match take(p, 1)?[0] {
        n @ 0..=250 => Ok(n as usize),
        252 => Ok(u16::from_le_bytes(take(p, 2)?.try_into().map_err(|_| invalid())?) as usize),
        _ => Err(invalid()),
    }
}
fn attr<'a>(p: &mut &'a [u8]) -> io::Result<&'a str> {
    let n = len(p)?;
    std::str::from_utf8(take(p, n)?).map_err(|_| invalid())
}
pub fn login(mut p: &[u8], secure: bool) -> io::Result<Login<'_>> {
    let f = flags(p)?;
    if f & (V41 | SECURE) != (V41 | SECURE) || (f & SSL != 0) != secure || f & (32 | 0x4000000) != 0
    {
        return Err(invalid());
    }
    let charset = take(&mut p, 32)?[8];
    let user = string(&mut p)?;
    let n = len(&mut p)?;
    let response = take(&mut p, n)?;
    let db = if f & DATABASE != 0 {
        string(&mut p)?
    } else {
        ""
    };
    if f & PLUGIN != 0 {
        string(&mut p)?;
    }
    let mut app = None;
    if f & ATTRS != 0 && !p.is_empty() {
        let n = len(&mut p)?;
        let mut pairs = take(&mut p, n)?;
        while !pairs.is_empty() {
            let key = attr(&mut pairs)?;
            let value = attr(&mut pairs)?;
            if key == "program_name" || (key == "_client_name" && app.is_none()) {
                app = Some(value)
            }
        }
    }
    Ok(Login {
        user,
        db,
        response,
        charset,
        app,
    })
}
pub fn scramble(password: &str, salt: &[u8]) -> Vec<u8> {
    if password.is_empty() {
        return vec![];
    }
    let hash = Sha1::digest(password.as_bytes());
    let mask = Sha1::new()
        .chain_update(salt)
        .chain_update(Sha1::digest(hash))
        .finalize();
    hash.iter().zip(mask.iter()).map(|(a, b)| a ^ b).collect()
}
pub fn preamble(flags: u32, charset: u8) -> Vec<u8> {
    let mut p = flags.to_le_bytes().to_vec();
    p.extend(0x1000000u32.to_le_bytes());
    p.push(charset);
    p.resize(32, 0);
    p
}
pub fn response(f: u32, charset: u8, user: &str, db: &str, auth: &[u8], app: &str) -> Vec<u8> {
    let mut p = preamble(f, charset);
    p.extend(user.as_bytes());
    p.push(0);
    p.push(auth.len() as u8);
    p.extend(auth);
    if f & DATABASE != 0 {
        p.extend(db.as_bytes());
        p.push(0);
    }
    if f & PLUGIN != 0 {
        p.extend(NATIVE);
    }
    if f & ATTRS != 0 {
        let name = &app.as_bytes()[..app.len().min(63)];
        p.extend([(14 + name.len()) as u8, 12]);
        p.extend(b"program_name");
        p.push(name.len() as u8);
        p.extend(name);
    }
    p
}
pub fn refusal(reason: &str) -> Vec<u8> {
    let mut p = b"\xff\x15\x04#28000".to_vec();
    p.extend(reason.as_bytes());
    p
}

#[test]
fn round_trip() {
    let salt = [1; 20];
    let (flags, parsed) = server(&greeting(&salt, true)).unwrap();
    assert_eq!(parsed, salt);
    let response = response(flags, 45, "alice", "db", &[], "hodl");
    let client = login(&response, true).unwrap();
    assert_eq!(
        (client.db, client.user, client.app),
        ("db", "alice", Some("hodl"))
    );
    assert!(login(&response, false).is_err());
    for i in 0..response.len() {
        let _ = login(&response[..i], true);
    }
}
