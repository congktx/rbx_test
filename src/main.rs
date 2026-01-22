mod split;
mod config;

use crate::split::run_split_log;
use rusqlite::{Connection, OptionalExtension};
use serde::{Serialize, Deserialize};
use std::collections::HashSet;
use std::collections::HashMap;
use std::fs;
use crate::fs::File;
use std::io::BufReader;
use std::io::BufWriter;
use std::io::BufRead;
use std::io::Write;

fn open_db(path: &str) -> Connection {
    let conn = Connection::open(path).expect("open sqlite");
    conn.execute_batch(
        r#"
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = NORMAL;
        PRAGMA temp_store = MEMORY;
        PRAGMA cache_size = -200000; 
        "#,
    ).expect("pragma");
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS user_state (
          customer_id TEXT PRIMARY KEY,
          state   BLOB NOT NULL
        );
        "#,
    ).expect("create table");
    conn
}

#[derive(Serialize, Deserialize, Debug, Clone)]
struct UserState {
    last_day: i32,
    day_continuous: u32,
    page_unique: HashSet<String>,
    date_valid: bool,
    page_valid: bool,
}

impl Default for UserState {
    fn default() -> Self {
        Self {
            last_day: -1,
            day_continuous: 0,
            page_unique: HashSet::new(),
            date_valid: false,
            page_valid: false,
        }
    }
}

fn day_from_timestamp(ts: i64) -> i32 {
    (ts / 86_400) as i32
}

fn deserialize_state(bytes: &[u8]) -> UserState {
    bincode::deserialize(bytes).expect("deserialize failed")
}

fn update_state(
    mut state: UserState,
    ts: i64,
    page_id: &str,
) -> UserState {
    let day_continuous_need = config::CONFIG.day_continuous_need.clone();
    let page_unique_need = config::CONFIG.page_unique_need.clone();

    let current_day = day_from_timestamp(ts);
    if state.last_day == -1 {
        state.day_continuous = 1;
    } else if current_day == state.last_day {
    } else if current_day == state.last_day + 1 {
        state.day_continuous += 1;
    } else {
        state.day_continuous = 1;
    }
    state.last_day = current_day;
    if state.day_continuous >= day_continuous_need {
        state.date_valid = true;
    }
    if state.page_unique.len() < page_unique_need {
        state.page_unique.insert(page_id.to_string());
        if state.page_unique.len() >= page_unique_need {
            state.page_valid = true;
        }
    }
    state
}

fn process_batch(
    conn: &mut Connection,
    logs: &[(i64, String, String)], 
) -> anyhow::Result<()> {
    let tx = conn.transaction()?;

    {
      let mut select_stmt = tx.prepare(
          "SELECT state FROM user_state WHERE customer_id = ?1"
      )?;

      let mut upsert_stmt = tx.prepare(
          r#"
          INSERT INTO user_state(customer_id, state)
          VALUES (?1, ?2)
          ON CONFLICT(customer_id)
          DO UPDATE SET state = excluded.state
          "#
      )?;

      let mut cache: HashMap<&str, UserState> = HashMap::new();

      for (ts, page_id, customer_id) in logs {
          let cid = customer_id.as_str();

          let state = if let Some(s) = cache.get(cid) {
              s.clone()
          } else {
              let raw: Option<Vec<u8>> = select_stmt
                  .query_row([cid], |r| r.get(0))
                  .optional()?;

              let s = match raw {
                  Some(b) => bincode::deserialize(&b)?,
                  None => UserState::default(),
              };
              cache.insert(cid, s.clone());
              s
          };

          let new_state = update_state(state, *ts, page_id);
          cache.insert(cid, new_state);
      }

      for (cid, state) in cache {
          let encoded = bincode::serialize(&state)?;
          upsert_stmt.execute((cid, encoded))?;
      }
    }

    tx.commit()?;
    Ok(())
}

fn main() -> anyhow::Result<()> {
    run_split_log()?;

    let mut conn = open_db("./sql/user_state.sqlite");

    let mut entries: Vec<_> = fs::read_dir(config::CONFIG.path_folder_log.clone() + "/split")?
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.path()
                .extension()
                .map(|ext| ext == "log")
                .unwrap_or(false)
        })
        .collect();

    entries.sort_by_key(|e| e.path());

    for entry in entries {
      let path = entry.path();
      let file = File::open(path)?;
      let reader = BufReader::new(file);

      let batch_size: usize = 5000;
      let mut buffer: Vec<(i64, String, String)> = Vec::with_capacity(batch_size);

      for line in reader.lines() {
          let line = line?;
          let mut parts = line.split(' ');
          let ts: i64 = parts.next().unwrap().parse().unwrap();
          let page_id = parts.next().unwrap().to_string();
          let customer_id = parts.next().unwrap().to_string();
          buffer.push((ts, page_id, customer_id));
          if buffer.len() >= batch_size {
              process_batch(&mut conn, &buffer)?;
              buffer.clear();
          }
      }

      if !buffer.is_empty() {
          process_batch(&mut conn, &buffer)?;
      }
    }

    let _ = export_valid_customers(&mut conn, "loyal_customers.log");

    Ok(())
}

pub fn export_valid_customers(
    conn: &mut Connection,
    output_path: &str,
) -> anyhow::Result<()>
{
    let file = File::create(output_path)?;
    let mut writer = BufWriter::new(file);

    let mut stmt = conn
        .prepare("SELECT customer_id, state FROM user_state")
        .expect("prepare select");

    let mut rows = stmt.query([]).expect("query");

    let mut total: u64 = 0;
    let mut matched: u64 = 0;

    while let Some(row) = rows.next().expect("row") {
        let customer_id: String = row.get(0).expect("customer_id");
        let blob: Vec<u8> = row.get(1).expect("state blob");

        let state = deserialize_state(&blob);
        println!("{} {} {} {}", customer_id, state.page_unique.len(), state.date_valid, state.day_continuous);

        total += 1;

        if state.date_valid && state.page_valid {
            writeln!(writer, "{}", customer_id)?;
            matched += 1;
        }
    }

    writer.flush()?;

    println!(
        "Export done. total_users={}, matched={}",
        total, matched
    );

    Ok(())
}