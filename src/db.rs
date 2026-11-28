use std::path::PathBuf;

use chrono::Local;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};

use crate::models::{EnvType, Environment, HyperVVm, SessionLog, SharedFolder};

const SCHEMA: &str = r#"
PRAGMA foreign_keys = ON;
PRAGMA busy_timeout = 3000;

CREATE TABLE IF NOT EXISTS environments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    env_type TEXT NOT NULL CHECK (env_type IN ('SANDBOX', 'HYPERV')),
    hyperv_vm_name TEXT,
    description TEXT NOT NULL DEFAULT '',
    memory_mb INTEGER NOT NULL DEFAULT 4096,
    vgpu_enabled INTEGER NOT NULL DEFAULT 0,
    isolate_lan INTEGER NOT NULL DEFAULT 1,
    disable_clipboard INTEGER NOT NULL DEFAULT 1,
    protected_client INTEGER NOT NULL DEFAULT 1,
    disable_av INTEGER NOT NULL DEFAULT 1,
    auto_install_chrome INTEGER NOT NULL DEFAULT 0,
    github_repo_url TEXT NOT NULL DEFAULT '',
    run_count INTEGER NOT NULL DEFAULT 0,
    last_run_at TEXT,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS shared_folders (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    env_id INTEGER NOT NULL REFERENCES environments(id) ON DELETE CASCADE,
    host_path TEXT NOT NULL,
    read_only INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS session_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    env_id INTEGER NOT NULL REFERENCES environments(id) ON DELETE CASCADE,
    action TEXT NOT NULL,
    details TEXT NOT NULL DEFAULT '',
    timestamp TEXT NOT NULL
);

CREATE UNIQUE INDEX IF NOT EXISTS idx_hyperv_vm_name
    ON environments(hyperv_vm_name)
    WHERE hyperv_vm_name IS NOT NULL;
"#;

pub fn database_path() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("Could not locate the executable: {e}"))?;
    let dir = exe
        .parent()
        .ok_or("Could not find the folder that contains the executable")?;
    Ok(dir.join("sandbox_manager.db"))
}

pub fn open() -> Result<Connection, String> {
    let path = database_path()?;
    let conn = Connection::open(&path)
        .map_err(|e| format!("Could not open {}: {e}", path.display()))?;
    conn.execute_batch(SCHEMA)
        .map_err(|e| format!("Could not create the schema: {e}"))?;
    Ok(conn)
}

pub fn now_string() -> String {
    Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

fn bit(value: bool) -> i64 {
    if value { 1 } else { 0 }
}

fn map_env(row: &rusqlite::Row<'_>) -> rusqlite::Result<Environment> {
    let env_type: String = row.get(2)?;
    Ok(Environment {
        id: row.get(0)?,
        name: row.get(1)?,
        env_type: EnvType::parse(&env_type),
        hyperv_vm_name: row.get(3)?,
        description: row.get(4)?,
        memory_mb: row.get(5)?,
        vgpu_enabled: row.get::<_, i64>(6)? != 0,
        isolate_lan: row.get::<_, i64>(7)? != 0,
        disable_clipboard: row.get::<_, i64>(8)? != 0,
        protected_client: row.get::<_, i64>(9)? != 0,
        disable_av: row.get::<_, i64>(10)? != 0,
        auto_install_chrome: row.get::<_, i64>(11)? != 0,
        github_repo_url: row.get(12)?,
        run_count: row.get(13)?,
        last_run_at: row.get(14)?,
        created_at: row.get(15)?,
    })
}

const ENV_COLUMNS: &str = "id, name, env_type, hyperv_vm_name, description, memory_mb, \
vgpu_enabled, isolate_lan, disable_clipboard, protected_client, disable_av, \
auto_install_chrome, github_repo_url, run_count, last_run_at, created_at";

pub fn list_environments(conn: &Connection) -> Result<Vec<Environment>, String> {
    let sql = format!(
        "SELECT {ENV_COLUMNS} FROM environments ORDER BY CASE env_type WHEN 'SANDBOX' THEN 0 ELSE 1 END, name COLLATE NOCASE"
    );
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], map_env)
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn insert_sandbox(conn: &Connection, name: &str) -> Result<i64, String> {
    conn.execute(
        "INSERT INTO environments (
            name, env_type, description, memory_mb, vgpu_enabled, isolate_lan,
            disable_clipboard, protected_client, disable_av, auto_install_chrome,
            github_repo_url, run_count, created_at
        ) VALUES (?1, 'SANDBOX', '', 4096, 0, 1, 1, 1, 1, 0, '', 0, ?2)",
        params![name, now_string()],
    )
    .map_err(|e| e.to_string())?;
    Ok(conn.last_insert_rowid())
}

pub fn update_environment(conn: &Connection, env: &Environment) -> Result<(), String> {
    let memory = if env.env_type == EnvType::Sandbox {
        env.memory_mb.clamp(2048, 16384)
    } else {
        env.memory_mb.max(0)
    };
    conn.execute(
        "UPDATE environments SET
            name = ?1,
            description = ?2,
            memory_mb = ?3,
            vgpu_enabled = ?4,
            isolate_lan = ?5,
            disable_clipboard = ?6,
            protected_client = ?7,
            disable_av = ?8,
            auto_install_chrome = ?9,
            github_repo_url = ?10
         WHERE id = ?11",
        params![
            env.name.trim(),
            env.description,
            memory,
            bit(env.vgpu_enabled),
            bit(env.isolate_lan),
            bit(env.disable_clipboard),
            bit(env.protected_client),
            bit(env.disable_av),
            bit(env.auto_install_chrome),
            env.github_repo_url.trim(),
            env.id,
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn delete_environment(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute("DELETE FROM environments WHERE id = ?1", params![id])
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn mark_started(conn: &Connection, id: i64) -> Result<(), String> {
    conn.execute(
        "UPDATE environments SET run_count = run_count + 1, last_run_at = ?1 WHERE id = ?2",
        params![now_string(), id],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn list_folders(conn: &Connection, env_id: i64) -> Result<Vec<SharedFolder>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, env_id, host_path, read_only FROM shared_folders WHERE env_id = ?1 ORDER BY id",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![env_id], |row| {
            Ok(SharedFolder {
                id: row.get(0)?,
                env_id: row.get(1)?,
                host_path: row.get(2)?,
                read_only: row.get::<_, i64>(3)? != 0,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn replace_folders(conn: &Connection, env_id: i64, folders: &[SharedFolder]) -> Result<(), String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM shared_folders WHERE env_id = ?1", params![env_id])
        .map_err(|e| e.to_string())?;
    for folder in folders {
        let path = folder.host_path.trim();
        if path.is_empty() {
            continue;
        }
        tx.execute(
            "INSERT INTO shared_folders (env_id, host_path, read_only) VALUES (?1, ?2, ?3)",
            params![env_id, path, bit(folder.read_only)],
        )
        .map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn list_logs(conn: &Connection, env_id: i64, limit: i64) -> Result<Vec<SessionLog>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, env_id, action, details, timestamp
             FROM session_logs WHERE env_id = ?1
             ORDER BY id DESC LIMIT ?2",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![env_id, limit], |row| {
            Ok(SessionLog {
                id: row.get(0)?,
                env_id: row.get(1)?,
                action: row.get(2)?,
                details: row.get(3)?,
                timestamp: row.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn add_log(conn: &Connection, env_id: i64, action: &str, details: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO session_logs (env_id, action, details, timestamp) VALUES (?1, ?2, ?3, ?4)",
        params![env_id, action, details, now_string()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn sync_hyperv(conn: &mut Connection, vms: &[HyperVVm]) -> Result<(), String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let names: Vec<String> = vms.iter().map(|vm| vm.name.clone()).collect();
    if names.is_empty() {
        tx.execute("DELETE FROM environments WHERE env_type = 'HYPERV'", [])
            .map_err(|e| e.to_string())?;
    } else {
        let placeholders = std::iter::repeat_n("?", names.len())
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!(
            "DELETE FROM environments WHERE env_type = 'HYPERV' AND hyperv_vm_name NOT IN ({placeholders})"
        );
        tx.execute(&sql, params_from_iter(names.iter()))
            .map_err(|e| e.to_string())?;
    }

    for vm in vms {
        let existing: Option<i64> = tx
            .query_row(
                "SELECT id FROM environments WHERE hyperv_vm_name = ?1",
                params![vm.name],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| e.to_string())?;
        if let Some(id) = existing {
            tx.execute(
                "UPDATE environments SET memory_mb = ?1 WHERE id = ?2",
                params![vm.memory_mb.max(0), id],
            )
            .map_err(|e| e.to_string())?;
        } else {
            tx.execute(
                "INSERT INTO environments (
                    name, env_type, hyperv_vm_name, description, memory_mb, vgpu_enabled,
                    isolate_lan, disable_clipboard, protected_client, disable_av,
                    auto_install_chrome, github_repo_url, run_count, created_at
                ) VALUES (?1, 'HYPERV', ?2, '', ?3, 0, 1, 1, 1, 1, 0, '', 0, ?4)",
                params![vm.name, vm.name, vm.memory_mb.max(0), now_string()],
            )
            .map_err(|e| e.to_string())?;
        }
    }

    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}
