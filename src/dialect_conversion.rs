/*
 * CatSQL - the low cost SQL Terminal!
 * Copyright (C) 2026, Float314.
 *
 * This program is free software; you can redistribute it and/or
 * modify it under the terms of the GNU Lesser General Public
 * License as published by the Free Software Foundation; either
 * version 3 of the License, or (at your option) any later version.

 * This program is distributed in the hope that it will be useful,
 * but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the GNU
 * Lesser General Public License for more details.
 *
 * You should have received a copy of the GNU Lesser General Public License
 * along with this program; if not, write to the Free Software Foundation,
 * Inc., 51 Franklin Street, Fifth Floor, Boston, MA  02110-1301, USA.
 */

/*!
 * SQL dialect conversion for CatSQL.
 *
 * CatSQL lets the user write queries in MySQL, PostgreSQL, Generic or ANSI
 * syntax, but every query is ultimately executed by libsql, which only speaks
 * SQLite. This module is the single place that translates the selected query
 * dialect into SQLite before the rest of the program parses and executes it.
 *
 * The heavy lifting is done by `polyglot-sql`; this module only contains the
 * CatSQL -> polyglot dialect mapping and the small amount of glue needed to
 * feed the result into `sqlparser`/`libsql`.
 */

use polyglot_sql::{transpile, DialectType};
use sqlparser::{
    ast::Statement,
    dialect::SQLiteDialect,
    parser::{Parser, ParserError},
};

use crate::configfile::SQLDialect;

/// The dialect CatSQL executes against.
///
/// libsql is a SQLite-compatible engine, so every statement has to be parsed
/// and executed as SQLite after `polyglot-sql` has translated it.
pub fn sqlite_dialect() -> SQLiteDialect {
    SQLiteDialect {}
}

/// Turn CatSQL's configured dialect into the matching `polyglot-sql` dialect.
fn polyglot_dialect(dialect: SQLDialect) -> DialectType {
    match dialect {
        SQLDialect::MySQLDialect => DialectType::MySQL,
        SQLDialect::SQLParserDialect => DialectType::Generic,
        SQLDialect::PostgreSQLDialect => DialectType::PostgreSQL,
        // `polyglot-sql` has no separate ANSI variant. Generic is the closest
        // match and understands standard SQL without engine-specific quirks.
        SQLDialect::AnsiDialect => DialectType::Generic,
    }
}

/// Translate SQL written in the configured dialect into SQLite.
///
/// The input may contain more than one statement. The returned vector holds
/// one SQLite statement per element, ready to be parsed with
/// [`parse_sqlite`] and executed by libsql.
pub fn convert_to_sqlite(
    query: &str,
    dialect: SQLDialect,
) -> Result<Vec<String>, polyglot_sql::Error> {
    transpile(query, polyglot_dialect(dialect), DialectType::SQLite)
}

/// Parse SQL that has already been converted to the SQLite dialect.
///
/// This intentionally uses `sqlparser`'s `SQLiteDialect` instead of the
/// user-selected dialect, because CatSQL always executes against SQLite.
pub fn parse_sqlite(query: &str) -> Result<Vec<Statement>, ParserError> {
    Parser::parse_sql(&sqlite_dialect(), query)
}

/// Convert a query from the selected dialect and parse it as SQLite.
///
/// This is a convenience wrapper around [`convert_to_sqlite`] and
/// [`parse_sqlite`] for callers that only care about the resulting AST.
pub fn convert_and_parse(
    query: &str,
    dialect: SQLDialect,
) -> Result<Vec<Statement>, Box<dyn std::error::Error>> {
    let mut statements = Vec::new();

    for sqlite_query in convert_to_sqlite(query, dialect)? {
        statements.extend(parse_sqlite(&sqlite_query)?);
    }

    Ok(statements)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_catsql_dialects_to_polyglot() {
        assert_eq!(polyglot_dialect(SQLDialect::MySQLDialect), DialectType::MySQL);
        assert_eq!(
            polyglot_dialect(SQLDialect::PostgreSQLDialect),
            DialectType::PostgreSQL
        );
        assert_eq!(
            polyglot_dialect(SQLDialect::SQLParserDialect),
            DialectType::Generic
        );
        assert_eq!(polyglot_dialect(SQLDialect::AnsiDialect), DialectType::Generic);
    }

    #[test]
    fn converts_mysql_to_sqlite() {
        let converted = convert_to_sqlite(
            "SELECT IF(uid > 1, token, 'none') FROM sqlexample",
            SQLDialect::MySQLDialect,
        )
        .expect("MySQL query should convert to SQLite");

        assert_eq!(converted.len(), 1);
        assert!(
            !converted[0].contains("IF("),
            "MySQL IF() should be rewritten for SQLite, got: {}",
            converted[0]
        );

        // The converted statement must be valid SQLite.
        let ast = parse_sqlite(&converted[0]).expect("converted SQL should parse as SQLite");
        assert_eq!(ast.len(), 1);
    }

    #[test]
    fn converted_queries_run_against_sample_database() {
        let database_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("example_db.sqlite")
            .to_string_lossy()
            .into_owned();

        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("tokio runtime");

        runtime.block_on(async move {
            let db = libsql::Builder::new_local(database_path)
                .build()
                .await
                .expect("open sample database");
            let connection = db.connect().expect("connect to sample database");

            let converted = convert_to_sqlite(
                "SELECT IF(uid > 1, token, 'none') FROM sqlexample ORDER BY uid LIMIT 3",
                SQLDialect::MySQLDialect,
            )
            .expect("convert MySQL query");

            let ast = parse_sqlite(&converted[0]).expect("parse converted SQLite query");
            let query = ast[0].to_string();

            let mut rows = connection.query(&query, ()).await.expect("run query");
            let mut values = Vec::new();

            while let Some(row) = rows.next().await.expect("read row") {
                let value = match row.get_value(0).expect("first column") {
                    libsql::Value::Text(text) => text,
                    other => panic!("expected text result, got {other:?}"),
                };
                values.push(value);
            }

            assert_eq!(values, vec!["none", "tok000002", "tok000003"]);
        });
    }
}
