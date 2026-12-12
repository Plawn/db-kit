#[cfg(feature = "postgres")]
pub mod postgres {
    pub const SSL_REQUEST: u32 = 80877103;
    pub const GSSENC_REQUEST: u32 = 80877104;
    pub const CANCEL_REQUEST: u32 = 80877102;
}
#[cfg(feature = "mysql")]
pub mod mysql;
#[cfg(feature = "clickhouse")]
pub mod native;
#[cfg(feature = "clickhouse")]
pub mod clickhouse {
    pub const DATABASE: &str = "x-clickhouse-database";
    pub const USER: &str = "x-clickhouse-user";
    pub const KEY: &str = "x-clickhouse-key";
}
