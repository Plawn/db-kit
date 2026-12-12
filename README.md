# db-kit

Shared Rust vocabulary for database applications. The workspace has no GUI,
gateway policy, identity provider, storage or secret management dependencies.

- db-core owns the serializable engine and wire protocol types, default ports and SQL dialect helpers.
- db-catalog describes relations, columns, indexes and keys.
- db-protocol exposes the PostgreSQL constants, bounded MySQL and ClickHouse Native handshakes and ClickHouse HTTP headers. Enable only the wire features needed by the consumer.

Run cargo test --workspace --all-features. To check the local pgate snapshot, run
sh scripts/check-db-kit.sh from the pgate checkout. Both pgate and Hodl use that
same snapshot until the crates are released together. Keep the serialized engine
names stable for stored connections and the gateway API.
