use openlastro_postgres::{
    access::{self, Error, Operation},
    bootstrap,
    destination::Destinations,
    systems,
};
use postgres::{Client, NoTls};
use std::env;

#[test]
#[ignore = "requires a disposable catalog and a distinct empty destination"]
fn resume_after_claim() {
    let url = env::var("OL_TEST_URL").unwrap();
    let target = env::var("OL_TEST_A").unwrap();
    let token = bootstrap::initialize(&url, "sample", "owner").unwrap();
    let mut db = Client::connect(&url, NoTls).unwrap();
    let actor = access::execute(&mut db, &token, Operation::Discover)
        .unwrap()
        .identity;
    let targets = Destinations::new([
        ("approved".into(), target.clone()),
        ("alias".into(), target.clone()),
    ])
    .unwrap();
    db.batch_execute(
        "ALTER TABLE catalog.systems ADD CONSTRAINT simulate_failure CHECK(status='pending')",
    )
    .unwrap();
    let create = |db: &mut Client| systems::register(db, &targets, &actor, "finance", "approved");
    assert!(matches!(create(&mut db), Err(Error::Storage)));
    assert!(systems::visible(&mut db, &actor, None).unwrap().is_empty());
    let mut local = Client::connect(&target, NoTls).unwrap();
    let original: String = local
        .query_one(
            "SELECT system_id::text FROM openlastro.database_identity",
            &[],
        )
        .unwrap()
        .get(0);
    db.batch_execute("ALTER TABLE catalog.systems DROP CONSTRAINT simulate_failure")
        .unwrap();
    assert_eq!(create(&mut db).unwrap().id, original);
    assert!(matches!(create(&mut db), Err(Error::Conflict)));
    assert!(matches!(
        systems::register(&mut db, &targets, &actor, "other", "alias"),
        Err(Error::Conflict)
    ));
    assert_eq!(systems::visible(&mut db, &actor, None).unwrap().len(), 1);
    let mut metadata = db.transaction().unwrap();
    metadata
        .batch_execute(include_str!("components.sql"))
        .unwrap();
    metadata.rollback().unwrap();
    db.batch_execute("UPDATE catalog.permissions SET revoked_at=now()")
        .unwrap();
    assert!(systems::visible(&mut db, &actor, None).unwrap().is_empty());
    for id in [&original, "00000000-0000-4000-8000-000000000000"] {
        assert!(matches!(
            systems::visible(&mut db, &actor, Some(id)),
            Err(Error::Hidden)
        ));
    }
    assert!(matches!(create(&mut db), Err(Error::Hidden)));
    assert_eq!(
        db.query_one(
            "SELECT count(*) FROM audit.audit_events WHERE outcome='denied' AND object_id IS NULL",
            &[]
        )
        .unwrap()
        .get::<_, i64>(0),
        3
    );
}
