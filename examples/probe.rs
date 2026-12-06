use polyglot_sql::{Dialect, DialectType};

fn main() {
    let cases = [
        "SELECT * FROM sqlexample",
        "SELECT IFNULL(token, 'x') FROM sqlexample LIMIT 2",
        "CREATE TABLE t (id INT PRIMARY KEY, name VARCHAR(10) NOT NULL)",
        "INSERT INTO sqlexample (uid, token) VALUES (99, 'tok000099')",
        "USE foo",
        "CREATE DATABASE foo",
        "SELECT `uid`, `token` FROM `sqlexample`",
        "SELECT NOW()",
    ];
    for (src, sql) in [
        (DialectType::MySQL, cases[0]),
        (DialectType::MySQL, cases[1]),
        (DialectType::MySQL, cases[2]),
        (DialectType::MySQL, cases[3]),
        (DialectType::MySQL, cases[4]),
        (DialectType::MySQL, cases[5]),
        (DialectType::MySQL, cases[6]),
        (DialectType::PostgreSQL, cases[7]),
        (DialectType::Generic, cases[0]),
    ] {
        let d = Dialect::get(src);
        match d.transpile(sql, DialectType::SQLite) {
            Ok(v) => println!("{:?} : {sql:?}\n  -> {v:?}", src),
            Err(e) => println!("{:?} : {sql:?}\n  ERR {e}", src),
        }
    }
}
