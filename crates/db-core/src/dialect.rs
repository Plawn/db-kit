//! Database dialect enum for SQL parsing and driver selection.

use serde::{Deserialize, Serialize};

/// Database dialect for SQL parsing and driver configuration.
///
/// This enum is used throughout the codebase to identify the target database
/// and adjust SQL generation/parsing behavior accordingly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DbDialect {
    #[default]
    PostgreSQL,
    MySQL,
    SQLite,
    DuckDB,
    ClickHouse,
    Doris,
    Neo4j,
    FalkorDB,
}

impl DbDialect {
    /// Returns whether this dialect uses Cypher (graph query language) instead of SQL.
    pub fn is_cypher(&self) -> bool {
        matches!(self, DbDialect::Neo4j | DbDialect::FalkorDB)
    }

    /// Returns whether this dialect supports dollar-quoted strings
    /// (`$$ ... $$`, `$tag$ ... $tag$`), e.g. PostgreSQL `DO` blocks and
    /// function bodies, DuckDB dollar-quoted constants, ClickHouse heredocs.
    ///
    /// False for MySQL/SQLite/Doris where `$` is a plain identifier character.
    pub fn supports_dollar_quoting(&self) -> bool {
        matches!(
            self,
            DbDialect::PostgreSQL | DbDialect::DuckDB | DbDialect::ClickHouse
        )
    }

    /// Returns the default schema name for this dialect.
    pub fn default_schema(&self) -> &'static str {
        match self {
            DbDialect::PostgreSQL => "public",
            DbDialect::MySQL => "default",
            DbDialect::SQLite => "main",
            DbDialect::DuckDB => "main",
            DbDialect::ClickHouse => "default",
            DbDialect::Doris => "default",
            DbDialect::Neo4j => "neo4j",
            DbDialect::FalkorDB => "default",
        }
    }

    /// Returns whether this dialect supports schemas.
    pub fn supports_schemas(&self) -> bool {
        match self {
            DbDialect::PostgreSQL => true,
            DbDialect::MySQL => true, // databases act as schemas
            DbDialect::SQLite => false,
            DbDialect::DuckDB => true,
            DbDialect::ClickHouse => true,
            DbDialect::Doris => true,    // databases act as schemas
            DbDialect::Neo4j => true,    // databases act as schemas
            DbDialect::FalkorDB => true, // graphs act as schemas
        }
    }

    /// Returns the identifier quote character for this dialect.
    pub fn quote_char(&self) -> char {
        match self {
            DbDialect::PostgreSQL => '"',
            DbDialect::MySQL => '`',
            DbDialect::SQLite => '"',
            DbDialect::DuckDB => '"',
            DbDialect::ClickHouse => '`',
            DbDialect::Doris => '`',
            DbDialect::Neo4j => '`',
            DbDialect::FalkorDB => '`',
        }
    }

    /// Quote an identifier for this dialect.
    ///
    /// Escapes any internal quote characters by doubling them to prevent SQL injection.
    pub fn quote_identifier(&self, ident: &str) -> String {
        let q = self.quote_char();
        let escaped = ident.replace(q, &format!("{}{}", q, q));
        format!("{}{}{}", q, escaped, q)
    }

    /// Render an identifier for insertion into an editor completion.
    ///
    /// Simple identifiers stay readable; reserved words, names containing
    /// punctuation/whitespace, and PostgreSQL mixed-case names are quoted so
    /// accepting a suggestion always produces valid SQL for the active dialect.
    pub fn completion_identifier(&self, ident: &str) -> String {
        if self.identifier_requires_quotes(ident) {
            self.quote_identifier(ident)
        } else {
            ident.to_string()
        }
    }

    /// Render a multipart identifier without collapsing its components into a
    /// single quoted name (`catalog`.`schema`, never `catalog.schema`).
    pub fn completion_identifier_path<'a>(
        &self,
        components: impl IntoIterator<Item = &'a str>,
    ) -> String {
        components
            .into_iter()
            .map(|component| self.completion_identifier(component))
            .collect::<Vec<_>>()
            .join(".")
    }

    fn identifier_requires_quotes(&self, ident: &str) -> bool {
        let mut chars = ident.chars();
        let Some(first) = chars.next() else {
            return true;
        };
        let structurally_simple = (first == '_' || first.is_ascii_alphabetic())
            && chars.all(|ch| ch == '_' || ch.is_ascii_alphanumeric() || ch == '$');
        let loses_case = matches!(self, DbDialect::PostgreSQL) && ident != ident.to_lowercase();

        !structurally_simple || loses_case || is_reserved_identifier(ident)
    }
}

fn is_reserved_identifier(identifier: &str) -> bool {
    matches!(
        identifier.to_ascii_uppercase().as_str(),
        "ALL"
            | "ALTER"
            | "AND"
            | "AS"
            | "ASC"
            | "BETWEEN"
            | "BY"
            | "CASE"
            | "CREATE"
            | "DELETE"
            | "DESC"
            | "DISTINCT"
            | "DROP"
            | "ELSE"
            | "END"
            | "EXISTS"
            | "FALSE"
            | "FROM"
            | "FULL"
            | "GROUP"
            | "HAVING"
            | "IN"
            | "INNER"
            | "INSERT"
            | "INTO"
            | "IS"
            | "JOIN"
            | "LEFT"
            | "LIKE"
            | "LIMIT"
            | "NOT"
            | "NULL"
            | "OFFSET"
            | "ON"
            | "OR"
            | "ORDER"
            | "OUTER"
            | "PRIMARY"
            | "REFERENCES"
            | "RIGHT"
            | "SELECT"
            | "SET"
            | "TABLE"
            | "THEN"
            | "TRUE"
            | "UNION"
            | "UNIQUE"
            | "UPDATE"
            | "VALUES"
            | "VIEW"
            | "WHEN"
            | "WHERE"
            | "WITH"
    )
}

impl std::fmt::Display for DbDialect {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let name = match self {
            DbDialect::PostgreSQL => "PostgreSQL",
            DbDialect::MySQL => "MySQL",
            DbDialect::SQLite => "SQLite",
            DbDialect::DuckDB => "DuckDB",
            DbDialect::ClickHouse => "ClickHouse",
            DbDialect::Doris => "Doris",
            DbDialect::Neo4j => "Neo4j",
            DbDialect::FalkorDB => "FalkorDB",
        };
        write!(f, "{}", name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_schema() {
        assert_eq!(DbDialect::PostgreSQL.default_schema(), "public");
        assert_eq!(DbDialect::SQLite.default_schema(), "main");
    }

    #[test]
    fn test_quote_identifier() {
        assert_eq!(DbDialect::PostgreSQL.quote_identifier("table"), "\"table\"");
        assert_eq!(DbDialect::MySQL.quote_identifier("table"), "`table`");
    }

    #[test]
    fn test_quote_identifier_escapes_quotes() {
        // PostgreSQL: internal " should be escaped as ""
        assert_eq!(
            DbDialect::PostgreSQL.quote_identifier("my\"table"),
            "\"my\"\"table\""
        );
        // MySQL: internal ` should be escaped as ``
        assert_eq!(DbDialect::MySQL.quote_identifier("my`table"), "`my``table`");
        // Doris: backtick dialect, internal ` should be escaped as ``
        assert_eq!(DbDialect::Doris.quote_identifier("ta`ble"), "`ta``ble`");
        // DuckDB: double-quote dialect, internal " should be escaped as ""
        assert_eq!(
            DbDialect::DuckDB.quote_identifier("ta\"ble"),
            "\"ta\"\"ble\""
        );
    }

    #[test]
    fn test_quote_identifier_blocks_injection() {
        // A malicious table name attempting to break out of the quoting must be
        // neutralized by doubling the quote char, keeping it a single identifier.
        assert_eq!(
            DbDialect::MySQL.quote_identifier("t`; DROP TABLE users; --"),
            "`t``; DROP TABLE users; --`"
        );
        assert_eq!(
            DbDialect::PostgreSQL.quote_identifier("t\"; DROP TABLE users; --"),
            "\"t\"\"; DROP TABLE users; --\""
        );
    }

    #[test]
    fn test_completion_identifier_quotes_only_when_needed() {
        assert_eq!(
            DbDialect::PostgreSQL.completion_identifier("users"),
            "users"
        );
        assert_eq!(
            DbDialect::PostgreSQL.completion_identifier("UserEvents"),
            "\"UserEvents\""
        );
        assert_eq!(
            DbDialect::PostgreSQL.completion_identifier("order"),
            "\"order\""
        );
        assert_eq!(DbDialect::MySQL.completion_identifier("order"), "`order`");
        assert_eq!(
            DbDialect::SQLite.completion_identifier("display name"),
            "\"display name\""
        );
    }

    #[test]
    fn completion_identifier_path_quotes_components_independently() {
        assert_eq!(
            DbDialect::Doris.completion_identifier_path(["lake house", "sales", "Order"]),
            "`lake house`.sales.`Order`"
        );
        assert_eq!(
            DbDialect::PostgreSQL.completion_identifier_path(["public", "Order"]),
            "public.\"Order\""
        );
    }
}
