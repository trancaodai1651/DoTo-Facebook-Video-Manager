use rusqlite::{params, Connection};
#[test]
fn migration_reopen_integrity_and_unique_target() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("smoke.sqlite");
    {
        let db = Connection::open(&path).unwrap();
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL;")
            .unwrap();
        db.execute_batch(include_str!("../migrations/001.sql"))
            .unwrap();
        db.execute_batch("INSERT INTO accounts VALUES('page:10','Test','page','','rev',0,0);
 INSERT INTO pages VALUES('page:10:10','10','Test','page:10','ref',1);
 INSERT INTO scan_sessions(page,start,end,size) VALUES('page:10:10','','',49);
 INSERT INTO deletion_jobs(scan,revision,page_id,total,confirmed) VALUES(1,'rev','10',2,1);
 INSERT INTO deletion_queues(job,position,status) VALUES(1,1,'Running'),(1,2,'Pending');
 INSERT INTO deletion_items(queue,post,status) VALUES(1,'10_100','Success'),(1,'10_101','Sending');").unwrap();
        assert!(db
            .execute(
                "INSERT INTO deletion_items(queue,post,status) VALUES(2,?,'Pending')",
                params!["10_100"]
            )
            .is_err());
        assert!(db
            .execute(
                "INSERT INTO deletion_items(queue,post,status) VALUES(99,'10_102','Pending')",
                []
            )
            .is_err());
    }
    let db = Connection::open(&path).unwrap();
    db.execute_batch(include_str!("../migrations/002.sql"))
        .unwrap();
    db.execute_batch(include_str!("../migrations/003.sql"))
        .unwrap();
    assert_eq!(
        db.query_row(
            "SELECT accept_changed FROM deletion_items WHERE post='10_101'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
    assert_eq!(
        db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
    assert_eq!(
        db.query_row(
            "SELECT status FROM deletion_items WHERE post='10_101'",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "Sending"
    );
    assert_eq!(
        db.query_row("SELECT success FROM queues WHERE id=1", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        1
    );
}
