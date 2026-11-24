//! Groups, labels and aliases of devices. Keyed by serial, so they survive
//! disconnects and do not require the device to be present.

use angonan_core::ports::{Database, GroupDirectory, Migration, SqlValue};
use angonan_core::{AppError, AppResult, DeviceId, EventBus};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    sql: "
        CREATE TABLE groups_group (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            name TEXT NOT NULL UNIQUE COLLATE NOCASE,
            position INTEGER NOT NULL
        );
        CREATE TABLE groups_member (
            group_id INTEGER NOT NULL REFERENCES groups_group(id) ON DELETE CASCADE,
            device TEXT NOT NULL,
            PRIMARY KEY (group_id, device)
        );
        CREATE TABLE groups_alias (device TEXT PRIMARY KEY, alias TEXT NOT NULL);
        CREATE TABLE groups_label (
            device TEXT NOT NULL,
            label TEXT NOT NULL COLLATE NOCASE,
            PRIMARY KEY (device, label)
        );",
}];

const NAME_MAX: usize = 60;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    pub id: u32,
    pub name: String,
    pub members: Vec<DeviceId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DeviceTag {
    pub id: DeviceId,
    pub alias: Option<String>,
    pub labels: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GroupsSnapshot {
    pub rev: u32,
    pub groups: Vec<Group>,
    pub tags: Vec<DeviceTag>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct GroupsChanged {
    pub rev: u32,
}

pub struct GroupsService {
    db: Arc<dyn Database>,
    bus: EventBus,
    rev: AtomicU32,
}

fn name(field: &str, value: &str) -> AppResult<String> {
    let v = value.trim();
    if v.is_empty() || v.chars().count() > NAME_MAX {
        return Err(AppError::validation(field, &format!("1..{NAME_MAX}")));
    }
    Ok(v.to_owned())
}

fn text(v: &SqlValue) -> String {
    v.as_text().unwrap_or_default().to_owned()
}

impl GroupsService {
    pub fn new(db: Arc<dyn Database>, bus: EventBus) -> AppResult<Self> {
        db.migrate("groups", MIGRATIONS)?;
        Ok(Self { db, bus, rev: AtomicU32::new(0) })
    }

    pub fn snapshot(&self) -> AppResult<GroupsSnapshot> {
        // Read first: a concurrent change then yields an older rev, never a missed one.
        let rev = self.rev.load(Ordering::Acquire);
        let mut groups: Vec<Group> = self
            .db
            .query("SELECT id, name FROM groups_group ORDER BY position, id", &[])?
            .iter()
            .map(|r| Group { id: r[0].as_int().unwrap_or(0) as u32, name: text(&r[1]), members: vec![] })
            .collect();
        for r in self.db.query("SELECT group_id, device FROM groups_member ORDER BY device", &[])? {
            if let Some(g) = groups.iter_mut().find(|g| Some(g.id as i64) == r[0].as_int()) {
                g.members.push(DeviceId::new(text(&r[1])));
            }
        }
        let mut tags: BTreeMap<String, DeviceTag> = BTreeMap::new();
        fn tag(tags: &mut BTreeMap<String, DeviceTag>, device: String) -> &mut DeviceTag {
            tags.entry(device.clone()).or_insert_with(|| DeviceTag {
                id: DeviceId(device),
                alias: None,
                labels: vec![],
            })
        }
        for r in self.db.query("SELECT device, alias FROM groups_alias", &[])? {
            tag(&mut tags, text(&r[0])).alias = Some(text(&r[1]));
        }
        for r in self.db.query("SELECT device, label FROM groups_label ORDER BY label", &[])? {
            tag(&mut tags, text(&r[0])).labels.push(text(&r[1]));
        }
        Ok(GroupsSnapshot { rev, groups, tags: tags.into_values().collect() })
    }

    pub fn create(&self, group: &str) -> AppResult<GroupsSnapshot> {
        let group = name("name", group)?;
        self.reject_duplicate(&group, 0)?;
        self.db.execute(
            "INSERT INTO groups_group (name, position)
             VALUES (?1, (SELECT COALESCE(MAX(position), 0) + 1 FROM groups_group))",
            &[group.into()],
        )?;
        self.changed()
    }

    pub fn rename(&self, id: u32, group: &str) -> AppResult<GroupsSnapshot> {
        let group = name("name", group)?;
        self.reject_duplicate(&group, id)?;
        let n = self.db.execute(
            "UPDATE groups_group SET name = ?1 WHERE id = ?2",
            &[group.into(), (id as i64).into()],
        )?;
        if n == 0 {
            return Err(AppError::validation("groupId", "unknown"));
        }
        self.changed()
    }

    fn reject_duplicate(&self, group: &str, except: u32) -> AppResult<()> {
        let rows = self.db.query(
            "SELECT 1 FROM groups_group WHERE name = ?1 AND id <> ?2",
            &[group.into(), (except as i64).into()],
        )?;
        if rows.is_empty() { Ok(()) } else { Err(AppError::validation("name", "duplicate")) }
    }

    pub fn remove(&self, id: u32) -> AppResult<GroupsSnapshot> {
        self.db.execute("DELETE FROM groups_group WHERE id = ?1", &[(id as i64).into()])?;
        self.changed()
    }

    pub fn reorder(&self, ids: &[u32]) -> AppResult<GroupsSnapshot> {
        let statements: Vec<_> = ids
            .iter()
            .enumerate()
            .map(|(n, id)| {
                (
                    "UPDATE groups_group SET position = ?1 WHERE id = ?2",
                    vec![SqlValue::Int(n as i64 + 1), SqlValue::Int(*id as i64)],
                )
            })
            .collect();
        self.db.transaction(&statements)?;
        self.changed()
    }

    pub fn assign(&self, id: u32, devices: &[DeviceId]) -> AppResult<GroupsSnapshot> {
        self.members("INSERT OR IGNORE INTO groups_member (group_id, device) VALUES (?1, ?2)", id, devices)
    }

    pub fn unassign(&self, id: u32, devices: &[DeviceId]) -> AppResult<GroupsSnapshot> {
        self.members("DELETE FROM groups_member WHERE group_id = ?1 AND device = ?2", id, devices)
    }

    fn members(&self, sql: &str, id: u32, devices: &[DeviceId]) -> AppResult<GroupsSnapshot> {
        let statements: Vec<_> = devices
            .iter()
            .map(|d| (sql, vec![SqlValue::Int(id as i64), SqlValue::Text(d.0.clone())]))
            .collect();
        self.db.transaction(&statements)?;
        self.changed()
    }

    /// An empty alias removes it.
    pub fn set_alias(&self, device: &DeviceId, alias: &str) -> AppResult<GroupsSnapshot> {
        if alias.trim().is_empty() {
            self.db.execute("DELETE FROM groups_alias WHERE device = ?1", &[device.as_str().into()])?;
        } else {
            self.db.execute(
                "INSERT INTO groups_alias (device, alias) VALUES (?1, ?2)
                 ON CONFLICT(device) DO UPDATE SET alias = excluded.alias",
                &[device.as_str().into(), name("alias", alias)?.into()],
            )?;
        }
        self.changed()
    }

    pub fn set_labels(&self, device: &DeviceId, labels: &[String]) -> AppResult<GroupsSnapshot> {
        let mut statements =
            vec![("DELETE FROM groups_label WHERE device = ?1", vec![device.as_str().into()])];
        for l in labels {
            statements.push((
                "INSERT OR IGNORE INTO groups_label (device, label) VALUES (?1, ?2)",
                vec![device.as_str().into(), name("label", l)?.into()],
            ));
        }
        self.db.transaction(&statements)?;
        self.changed()
    }

    fn changed(&self) -> AppResult<GroupsSnapshot> {
        let rev = self.rev.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
        self.bus.publish(GroupsChanged { rev });
        self.snapshot()
    }
}

impl GroupDirectory for GroupsService {
    fn members(&self, group: u32) -> AppResult<Option<Vec<DeviceId>>> {
        Ok(self.snapshot()?.groups.into_iter().find(|g| g.id == group).map(|g| g.members))
    }
}
