use openlastro_postgres::bootstrap::{Failure, initialize};
use postgres::{Client, NoTls};
use std::{env, thread};

#[test]
#[ignore = "requires a fresh disposable catalog owned by a restricted role"]
fn atomic_bootstrap() {
    let url = env::var("OL_TEST_URL").unwrap();
    let mut db = Client::connect(&url, NoTls).unwrap();
    assert!(
        db.query_one("SELECT to_regnamespace('catalog') IS NULL", &[])
            .unwrap()
            .get::<_, bool>(0)
    );
    assert!(matches!(
        initialize(&url, "sample", " "),
        Err(Failure::Storage)
    ));
    assert!(
        db.query_one("SELECT to_regnamespace('catalog') IS NULL", &[])
            .unwrap()
            .get::<_, bool>(0)
    );
    let mut results = thread::scope(|scope| {
        let start = || initialize(&url, "sample", "owner");
        let other = scope.spawn(start);
        [start(), other.join().unwrap()]
    });
    results.sort_by_key(Result::is_err);
    let token = results[0].as_ref().unwrap();
    assert!(matches!(results[1], Err(Failure::AlreadyInitialized)));
    assert!(
        db.query_one(
            "SELECT count(*)=1 FROM audit.audit_events a
        JOIN catalog.credentials c ON c.id=a.credential_id AND c.client_id=a.client_id
        JOIN catalog.permissions p ON p.object_id=a.object_id AND p.principal_id=c.client_id
        WHERE a.action='bootstrap' AND p.granted_by=c.client_id AND p.grantable
        AND c.secret_hash=sha256($1)",
            &[&token.as_bytes()]
        )
        .unwrap()
        .get::<_, bool>(0)
    );
    db.execute(
        "UPDATE catalog.migrations SET checksum=sha256('changed'::bytea) WHERE version=1",
        &[],
    )
    .unwrap();
    assert!(matches!(
        initialize(&url, "sample", "owner"),
        Err(Failure::MigrationMismatch)
    ));
}
