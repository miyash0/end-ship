use es_core::*;
use es_server::db::{self, Db, EntryRow, ServerRow};

fn server(id: &str, dir: &str) -> ServerRow {
    ServerRow {
        gateway_id: id.into(),
        display_name: id.into(),
        dir: dir.into(),
        target: Target {
            mc_version: "1.21.1".into(),
            loader: Loader::Fabric,
            loader_version: "0.16.5".into(),
        },
        server_address: None,
        enabled: true,
        disabled_message: None,
        created_at: 1,
    }
}

fn lock(rev: u64) -> Lockfile {
    Lockfile {
        format_version: 1,
        revision: rev,
        target: server("x", "/x").target,
        items: vec![],
    }
}

#[tokio::test]
async fn servers_roundtrip_and_unique_dir() {
    let d = Db::open_memory().unwrap();
    d.call(|c| db::servers::insert(c, &server("a", "/srv/a")))
        .await
        .unwrap();
    let got = d.call(|c| db::servers::get(c, "a")).await.unwrap().unwrap();
    assert_eq!(got, server("a", "/srv/a"));
    assert!(
        d.call(|c| db::servers::insert(c, &server("b", "/srv/a")))
            .await
            .is_err()
    );
    assert_eq!(d.call(|c| db::servers::list(c)).await.unwrap().len(), 1);
    let mut s = server("a", "/srv/a");
    s.enabled = false;
    s.disabled_message = Some("maintenance".into());
    d.call(move |c| db::servers::update(c, &s)).await.unwrap();
    assert!(
        !d.call(|c| db::servers::get(c, "a"))
            .await
            .unwrap()
            .unwrap()
            .enabled
    );
}

#[tokio::test]
async fn deleting_a_server_cascades() {
    let d = Db::open_memory().unwrap();
    d.call(|c| {
        db::servers::insert(c, &server("a", "/srv/a"))?;
        db::tokens::insert(c, "a", "shared", "hash1", 10)?;
        db::entries::replace_all(
            c,
            "a",
            &[EntryRow::modrinth("e1", "AAA", Requirement::Required)],
        )?;
        let r = db::revisions::insert(c, "a", &lock(0), "written", None)?;
        db::installed::replace_all(
            c,
            "a",
            &[db::InstalledRow {
                path: "mods/a.jar".into(),
                item_id: "modrinth:AAA".into(),
                sha512: "s".into(),
                revision: r,
            }],
        )?;
        db::servers::delete(c, "a")
    })
    .await
    .unwrap();
    let counts = d
        .call(|c| {
            let n = |t: &str| -> rusqlite::Result<i64> {
                c.query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0))
            };
            Ok((
                n("tokens")?,
                n("entries")?,
                n("revisions")?,
                n("installed_files")?,
            ))
        })
        .await
        .unwrap();
    assert_eq!(counts, (0, 0, 0, 0));
}

#[tokio::test]
async fn revisions_are_never_reused_and_published_skips_written() {
    let d = Db::open_memory().unwrap();
    let (r1, r2, r3, pub_rev, latest) = d
        .call(|c| {
            db::servers::insert(c, &server("a", "/srv/a"))?;
            let r1 = db::revisions::insert(c, "a", &lock(0), "published", None)?;
            let r2 = db::revisions::insert(c, "a", &lock(0), "written", None)?;
            db::revisions::delete_written(c, "a")?;
            let r3 = db::revisions::insert(c, "a", &lock(0), "written", Some("n"))?;
            let p = db::revisions::latest_published(c, "a")?.unwrap();
            let l = db::revisions::latest(c, "a")?.unwrap();
            Ok((r1, r2, r3, p, l))
        })
        .await
        .unwrap();
    assert_eq!((r1, r2, r3), (1, 2, 3));
    assert_eq!(pub_rev.revision, 1);
    assert_eq!(pub_rev.lock.revision, 1);
    assert_eq!(latest.revision, 3);
    assert_eq!(latest.note.as_deref(), Some("n"));
}

#[tokio::test]
async fn tokens_active_touch_and_revoke() {
    let d = Db::open_memory().unwrap();
    let (before, after) = d
        .call(|c| {
            db::servers::insert(c, &server("a", "/srv/a"))?;
            db::tokens::insert(c, "a", "shared", "h1", 10)?;
            let before = db::tokens::active_for(c, "a")?;
            db::tokens::touch(c, before[0].id, 20)?;
            db::tokens::revoke_all(c, "a", 30)?;
            Ok((
                db::tokens::active_for(c, "a")?,
                db::tokens::active_for(c, "a")?.len(),
            ))
        })
        .await
        .unwrap();
    assert!(before.is_empty());
    assert_eq!(after, 0);
}

#[tokio::test]
async fn file_db_uses_wal() {
    let t = tempfile::tempdir().unwrap();
    let d = Db::open(&t.path().join("g.db")).unwrap();
    let mode: String = d
        .call(|c| Ok(c.query_row("PRAGMA journal_mode", [], |r| r.get(0))?))
        .await
        .unwrap();
    assert_eq!(mode, "wal");
}
