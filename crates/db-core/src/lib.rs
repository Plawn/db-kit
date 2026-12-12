//! Engine vocabulary shared by database clients and gateways.
pub mod dialect;
pub use dialect::DbDialect;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Engine {
    Postgres,
    Mysql,
    Sqlite,
    Duckdb,
    Clickhouse,
    Doris,
    Neo4j,
    Falkordb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Protocol {
    Postgres,
    Mysql,
    ClickhouseHttp,
    ClickhouseNative,
    Bolt,
    Resp,
    Embedded,
}

impl Protocol {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Postgres => "postgres",
            Self::Mysql => "mysql",
            Self::ClickhouseHttp => "clickhouse_http",
            Self::ClickhouseNative => "clickhouse_native",
            Self::Bolt => "bolt",
            Self::Resp => "resp",
            Self::Embedded => "embedded",
        }
    }
}

impl Engine {
    pub const ALL: [Self; 8] = [
        Self::Postgres,
        Self::Mysql,
        Self::Sqlite,
        Self::Duckdb,
        Self::Clickhouse,
        Self::Doris,
        Self::Neo4j,
        Self::Falkordb,
    ];
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|e| e.as_str() == name)
    }
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Postgres => "postgres",
            Self::Mysql => "mysql",
            Self::Sqlite => "sqlite",
            Self::Duckdb => "duckdb",
            Self::Clickhouse => "clickhouse",
            Self::Doris => "doris",
            Self::Neo4j => "neo4j",
            Self::Falkordb => "falkordb",
        }
    }

    pub const fn protocols(self) -> &'static [Protocol] {
        use Protocol::*;
        match self {
            Self::Postgres => &[Postgres],
            Self::Mysql | Self::Doris => &[Mysql],
            Self::Clickhouse => &[ClickhouseHttp, ClickhouseNative],
            Self::Neo4j => &[Bolt],
            Self::Falkordb => &[Resp],
            Self::Sqlite | Self::Duckdb => &[Embedded],
        }
    }
    pub const fn default_protocol(self) -> Protocol {
        self.protocols()[0]
    }
    pub fn is_embedded(self) -> bool {
        self.default_protocol() == Protocol::Embedded
    }
    pub fn default_port(self, protocol: Protocol, secure: bool) -> Option<u16> {
        if !self.protocols().contains(&protocol) {
            return None;
        }
        Some(match protocol {
            Protocol::Postgres => 5432,
            Protocol::Mysql if self == Self::Doris => 9030,
            Protocol::Mysql => 3306,
            Protocol::Bolt => 7687,
            Protocol::Resp => 6379,
            Protocol::ClickhouseHttp => {
                if secure {
                    8443
                } else {
                    8123
                }
            }
            Protocol::ClickhouseNative => {
                if secure {
                    9440
                } else {
                    9000
                }
            }
            Protocol::Embedded => return None,
        })
    }
    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Postgres => "PostgreSQL",
            Self::Mysql => "MySQL",
            Self::Sqlite => "SQLite",
            Self::Duckdb => "DuckDB",
            Self::Clickhouse => "ClickHouse",
            Self::Doris => "Apache Doris",
            Self::Neo4j => "Neo4j",
            Self::Falkordb => "FalkorDB",
        }
    }
    pub const fn dialect(self) -> DbDialect {
        match self {
            Self::Postgres => DbDialect::PostgreSQL,
            Self::Mysql => DbDialect::MySQL,
            Self::Sqlite => DbDialect::SQLite,
            Self::Duckdb => DbDialect::DuckDB,
            Self::Clickhouse => DbDialect::ClickHouse,
            Self::Doris => DbDialect::Doris,
            Self::Neo4j => DbDialect::Neo4j,
            Self::Falkordb => DbDialect::FalkorDB,
        }
    }
}
#[test]
fn mysql_is_a_protocol_too() {
    assert_eq!(
        Engine::Doris.default_protocol(),
        Engine::Mysql.default_protocol()
    );
    assert_eq!(
        Engine::Doris.default_port(Protocol::Mysql, true),
        Some(9030)
    );
    assert_eq!(Engine::Doris.default_port(Protocol::Postgres, true), None);
    assert!(Engine::Duckdb.is_embedded());
}
