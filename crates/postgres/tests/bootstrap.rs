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
    use openlastro_postgres::access::{Error, Operation::*, execute};
    let first = execute(&mut db, token, Discover).unwrap().identity;
    assert_eq!(first.grants.len(), 1);
    db.batch_execute(
        "WITH added AS (INSERT INTO catalog.principals VALUES
        (gen_random_uuid(),'group','active') RETURNING id)
        INSERT INTO catalog.client_groups(id,name) SELECT id,'operators' FROM added;
        INSERT INTO catalog.group_memberships(group_id,client_id,granted_by)
        SELECT g.id,c.id,c.id FROM catalog.client_groups g CROSS JOIN catalog.clients c;
        INSERT INTO catalog.permissions(principal_id,action_id,object_id,object_kind,granted_by)
        SELECT g.id,p.action_id,p.object_id,p.object_kind,p.granted_by
        FROM catalog.client_groups g CROSS JOIN catalog.permissions p;
        UPDATE catalog.permissions SET revoked_at=now() WHERE grantable",
    )
    .unwrap();
    assert_eq!(
        execute(&mut db, token, Discover).unwrap().identity.grants,
        first.grants
    );
    db.batch_execute("UPDATE catalog.principals SET status='disabled' WHERE kind='group'")
        .unwrap();
    assert!(
        execute(&mut db, token, Discover)
            .unwrap()
            .identity
            .grants
            .is_empty()
    );
    db.batch_execute("UPDATE catalog.principals SET status='disabled' WHERE kind='client'")
        .unwrap();
    assert!(matches!(
        execute(&mut db, token, Discover),
        Err(Error::Denied)
    ));
    db.batch_execute(
        "UPDATE catalog.principals SET status='active';
        UPDATE catalog.credentials SET expires_at=now()",
    )
    .unwrap();
    assert!(matches!(
        execute(&mut db, token, Rotate),
        Err(Error::Denied)
    ));
    db.batch_execute("UPDATE catalog.credentials SET expires_at=NULL")
        .unwrap();
    let next = execute(&mut db, token, Rotate)
        .unwrap()
        .replacement
        .unwrap();
    assert!(matches!(
        execute(&mut db, token, Discover),
        Err(Error::Denied)
    ));
    assert_eq!(
        execute(&mut db, &next, Revoke).unwrap().identity.client,
        first.client
    );
    assert!(matches!(
        execute(&mut db, &next, Discover),
        Err(Error::Denied)
    ));
    assert_eq!(
        db.query_one(
            "SELECT count(*) FROM audit.audit_events WHERE outcome='denied'
        AND client_id IS NULL AND credential_id IS NULL",
            &[]
        )
        .unwrap()
        .get::<_, i64>(0),
        4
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
