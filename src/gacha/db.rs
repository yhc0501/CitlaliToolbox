//! 祈愿记录 SQLite 持久化，表结构与 C# 版 EF Core 完全一致，可直接读取旧 `Userdata.db`。

use std::path::Path;

use anyhow::{Context, Result};
use chrono::{DateTime, NaiveDateTime, TimeZone, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Archive {
    pub inner_id: String,
    pub uid: String,
    pub is_selected: bool,
}

#[derive(Debug, Clone)]
pub struct GachaItem {
    pub inner_id: String,
    pub archive_id: String,
    pub gacha_type: i32,
    pub query_type: i32,
    pub item_id: u32,
    pub time: DateTime<Utc>,
    pub id: i64,
}

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path).with_context(|| format!("打开数据库失败: {}", path.display()))?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        let db = Self { conn };
        db.ensure_schema()?;
        Ok(db)
    }

    fn ensure_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            r#"
            CREATE TABLE IF NOT EXISTS "gacha_archives" (
                "InnerId" TEXT NOT NULL CONSTRAINT "PK_gacha_archives" PRIMARY KEY,
                "IsSelected" INTEGER NOT NULL,
                "Uid" TEXT NOT NULL
            );
            CREATE TABLE IF NOT EXISTS "gacha_items" (
                "InnerId" TEXT NOT NULL CONSTRAINT "PK_gacha_items" PRIMARY KEY,
                "ArchiveId" TEXT NOT NULL,
                "GachaType" INTEGER NOT NULL,
                "Id" INTEGER NOT NULL,
                "ItemId" INTEGER NOT NULL,
                "QueryType" INTEGER NOT NULL,
                "Time" TEXT NOT NULL,
                CONSTRAINT "FK_gacha_items_gacha_archives_ArchiveId" FOREIGN KEY ("ArchiveId") REFERENCES "gacha_archives" ("InnerId") ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS "beyond_gacha_items" (
                "InnerId" TEXT NOT NULL CONSTRAINT "PK_beyond_gacha_items" PRIMARY KEY,
                "ArchiveId" TEXT NOT NULL,
                "GachaType" INTEGER NOT NULL,
                "Id" INTEGER NOT NULL,
                "IsUp" INTEGER NOT NULL,
                "ItemId" INTEGER NOT NULL,
                "QueryType" INTEGER NOT NULL,
                "ScheduleId" INTEGER NOT NULL,
                "Time" TEXT NOT NULL,
                CONSTRAINT "FK_beyond_gacha_items_gacha_archives_ArchiveId" FOREIGN KEY ("ArchiveId") REFERENCES "gacha_archives" ("InnerId") ON DELETE CASCADE
            );
            CREATE INDEX IF NOT EXISTS "IX_gacha_items_ArchiveId" ON "gacha_items" ("ArchiveId");
            "#,
        )?;
        Ok(())
    }

    pub fn archives(&self) -> Result<Vec<Archive>> {
        let mut stmt = self.conn.prepare(
            r#"SELECT "InnerId", "Uid", "IsSelected" FROM "gacha_archives" ORDER BY "IsSelected" DESC, "Uid" ASC"#,
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(Archive {
                inner_id: row.get(0)?,
                uid: row.get(1)?,
                is_selected: row.get::<_, i64>(2)? != 0,
            })
        })?;
        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        Ok(result)
    }

    pub fn get_or_create_archive(&self, uid: &str) -> Result<Archive> {
        if let Some(archive) = self.archive_by_uid(uid)? {
            return Ok(archive);
        }
        let archive = Archive {
            inner_id: Uuid::new_v4().to_string(),
            uid: uid.to_owned(),
            is_selected: false,
        };
        self.conn.execute(
            r#"INSERT INTO "gacha_archives" ("InnerId", "IsSelected", "Uid") VALUES (?1, ?2, ?3)"#,
            params![archive.inner_id, 0i64, archive.uid],
        )?;
        Ok(archive)
    }

    pub fn archive_by_uid(&self, uid: &str) -> Result<Option<Archive>> {
        self.conn
            .query_row(
                r#"SELECT "InnerId", "Uid", "IsSelected" FROM "gacha_archives" WHERE "Uid" = ?1 LIMIT 1"#,
                params![uid],
                |row| {
                    Ok(Archive {
                        inner_id: row.get(0)?,
                        uid: row.get(1)?,
                        is_selected: row.get::<_, i64>(2)? != 0,
                    })
                },
            )
            .optional()
            .map_err(Into::into)
    }

    pub fn delete_archive(&self, archive_id: &str) -> Result<()> {
        self.conn.execute(
            r#"DELETE FROM "gacha_items" WHERE "ArchiveId" = ?1"#,
            params![archive_id],
        )?;
        self.conn.execute(
            r#"DELETE FROM "beyond_gacha_items" WHERE "ArchiveId" = ?1"#,
            params![archive_id],
        )?;
        self.conn.execute(
            r#"DELETE FROM "gacha_archives" WHERE "InnerId" = ?1"#,
            params![archive_id],
        )?;
        Ok(())
    }

    pub fn set_selected(&self, archive_id: &str) -> Result<()> {
        self.conn.execute(r#"UPDATE "gacha_archives" SET "IsSelected" = 0"#, [])?;
        self.conn.execute(
            r#"UPDATE "gacha_archives" SET "IsSelected" = 1 WHERE "InnerId" = ?1"#,
            params![archive_id],
        )?;
        Ok(())
    }

    pub fn items(&self, archive_id: &str) -> Result<Vec<GachaItem>> {
        let mut stmt = self.conn.prepare(
            r#"SELECT "InnerId", "ArchiveId", "GachaType", "QueryType", "ItemId", "Time", "Id"
               FROM "gacha_items" WHERE "ArchiveId" = ?1 ORDER BY "Id" ASC"#,
        )?;
        let rows = stmt.query_map(params![archive_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i32>(2)?,
                row.get::<_, i32>(3)?,
                row.get::<_, u32>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, i64>(6)?,
            ))
        })?;
        let mut result = Vec::new();
        for row in rows {
            let (inner_id, archive_id, gacha_type, query_type, item_id, time, id) = row?;
            result.push(GachaItem {
                inner_id,
                archive_id,
                gacha_type,
                query_type,
                item_id,
                time: parse_db_time(&time),
                id,
            });
        }
        result.sort_by(|a, b| a.time.cmp(&b.time).then(a.id.cmp(&b.id)));
        Ok(result)
    }

    pub fn newest_id(&self, archive_id: &str, query_type: i32) -> Result<i64> {
        let value: Option<i64> = self
            .conn
            .query_row(
                r#"SELECT MAX("Id") FROM "gacha_items" WHERE "ArchiveId" = ?1 AND "QueryType" = ?2"#,
                params![archive_id, query_type],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        Ok(value.unwrap_or(0))
    }

    pub fn oldest_id(&self, archive_id: &str, query_type: i32) -> Result<i64> {
        let value: Option<i64> = self
            .conn
            .query_row(
                r#"SELECT MIN("Id") FROM "gacha_items" WHERE "ArchiveId" = ?1 AND "QueryType" = ?2"#,
                params![archive_id, query_type],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        Ok(value.unwrap_or(i64::MAX))
    }

    pub fn insert_items(&mut self, items: &[GachaItem]) -> Result<()> {
        let tx = self.conn.transaction()?;
        {
            let mut stmt = tx.prepare(
                r#"INSERT INTO "gacha_items" ("InnerId", "ArchiveId", "GachaType", "Id", "ItemId", "QueryType", "Time")
                   VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)"#,
            )?;
            for item in items {
                stmt.execute(params![
                    item.inner_id,
                    item.archive_id,
                    item.gacha_type,
                    item.id,
                    item.item_id,
                    item.query_type,
                    format_db_time(item.time),
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete_newer_than(&mut self, archive_id: &str, query_type: i32, end_id: i64) -> Result<usize> {
        let changed = self.conn.execute(
            r#"DELETE FROM "gacha_items" WHERE "ArchiveId" = ?1 AND "QueryType" = ?2 AND "Id" >= ?3"#,
            params![archive_id, query_type, end_id],
        )?;
        Ok(changed)
    }
}

pub fn format_db_time(time: DateTime<Utc>) -> String {
    // 与 EF Core SQLite 的 DateTimeOffset 文本格式保持一致：yyyy-MM-dd HH:mm:ss.FFFFFFF+00:00
    time.format("%Y-%m-%d %H:%M:%S%.f+00:00").to_string()
}

pub fn parse_db_time(text: &str) -> DateTime<Utc> {
    if let Ok(value) = DateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S%.f%:z") {
        return value.with_timezone(&Utc);
    }
    if let Ok(value) = DateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S%:z") {
        return value.with_timezone(&Utc);
    }
    if let Ok(value) = DateTime::parse_from_rfc3339(text) {
        return value.with_timezone(&Utc);
    }
    for format in ["%Y-%m-%d %H:%M:%S%.f", "%Y-%m-%d %H:%M:%S"] {
        if let Ok(naive) = NaiveDateTime::parse_from_str(text, format) {
            return Utc.from_utc_datetime(&naive);
        }
    }
    Utc.timestamp_opt(0, 0).single().unwrap_or_default()
}
