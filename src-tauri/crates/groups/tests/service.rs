use angonan_core::{AppError, DeviceId, EventBus};
use angonan_groups::{DeviceTag, GroupsChanged, GroupsService};
use angonan_storage::SqliteDatabase;
use std::sync::Arc;

fn service() -> (GroupsService, EventBus) {
    let bus = EventBus::new();
    let db = Arc::new(SqliteDatabase::in_memory().unwrap());
    (GroupsService::new(db, bus.clone()).unwrap(), bus)
}

fn d(s: &str) -> DeviceId {
    DeviceId::new(s)
}

#[test]
fn creates_renames_reorders_and_removes() {
    let (g, _) = service();
    g.create("Toko A").unwrap();
    let s = g.create("  Toko B ").unwrap();
    let ids: Vec<_> = s.groups.iter().map(|g| g.id).collect();
    assert_eq!(s.groups[1].name, "Toko B");
    let s = g.reorder(&[ids[1], ids[0]]).unwrap();
    assert_eq!(s.groups[0].name, "Toko B");
    let s = g.rename(ids[0], "Gudang").unwrap();
    assert_eq!(s.groups[1].name, "Gudang");
    let s = g.remove(ids[1]).unwrap();
    assert_eq!(s.groups.len(), 1);
}

#[test]
fn rejects_empty_and_duplicate_names() {
    let (g, _) = service();
    let id = g.create("A").unwrap().groups[0].id;
    assert!(matches!(g.create("a"), Err(AppError::Validation { .. })));
    assert!(matches!(g.create("   "), Err(AppError::Validation { .. })));
    assert!(g.rename(999, "X").is_err());
    g.rename(id, "a").unwrap(); // own name, other case
}

#[test]
fn members_can_be_in_several_groups_and_leave_with_the_group() {
    let (g, _) = service();
    g.create("A").unwrap();
    let s = g.create("B").unwrap();
    let (a, b) = (s.groups[0].id, s.groups[1].id);
    g.assign(a, &[d("1"), d("2"), d("1")]).unwrap();
    let s = g.assign(b, &[d("2")]).unwrap();
    assert_eq!(s.groups[0].members, [d("1"), d("2")]);
    let s = g.unassign(a, &[d("1")]).unwrap();
    assert_eq!(s.groups[0].members, [d("2")]);
    assert!(g.assign(999, &[d("1")]).is_err(), "unknown group");
    let s = g.remove(b).unwrap();
    assert_eq!(s.groups.len(), 1);
}

#[test]
fn aliases_and_labels() {
    let (g, _) = service();
    g.set_alias(&d("1"), " Kasir 1 ").unwrap();
    let s = g.set_labels(&d("1"), &["merah".into(), "Merah".into(), "lantai 2".into()]).unwrap();
    assert_eq!(
        s.tags,
        [DeviceTag {
            id: d("1"),
            alias: Some("Kasir 1".into()),
            labels: vec!["lantai 2".into(), "merah".into()]
        }]
    );
    g.set_labels(&d("1"), &[]).unwrap();
    assert!(g.set_alias(&d("1"), "").unwrap().tags.is_empty());
}

#[tokio::test]
async fn every_change_publishes_a_new_revision() {
    let (g, bus) = service();
    let mut rx = bus.subscribe::<GroupsChanged>();
    let s = g.create("A").unwrap();
    assert_eq!(rx.recv().await.unwrap().rev, s.rev);
    let s2 = g.set_alias(&d("1"), "x").unwrap();
    assert_eq!(rx.recv().await.unwrap().rev, s2.rev);
    assert!(s2.rev > s.rev);
}
