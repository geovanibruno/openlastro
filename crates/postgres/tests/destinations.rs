use openlastro_postgres::destination::{Binding, Destinations, Error};
use std::{env, thread};

#[test]
#[ignore = "requires two new disposable databases"]
fn isolated_claims() {
    let a = env::var("OL_TEST_A").unwrap();
    let b = env::var("OL_TEST_B").unwrap();
    let pool = Destinations::new([
        ("a".into(), a.clone()),
        ("alias".into(), a),
        ("b".into(), b),
    ])
    .unwrap();
    let finance = Binding {
        installation: "00000000-0000-4000-8000-000000000001",
        system: "00000000-0000-4000-8000-000000000002",
        database: "00000000-0000-4000-8000-000000000003",
        head: None,
    };
    let contracts = Binding {
        system: "00000000-0000-4000-8000-000000000004",
        database: "00000000-0000-4000-8000-000000000005",
        ..finance
    };
    assert_eq!(pool.claim("unknown", &finance), Err(Error::Unapproved));
    let (first, second) = thread::scope(|s| {
        let f = s.spawn(|| pool.claim("a", &finance));
        let c = pool.claim("alias", &contracts);
        match (f.join().unwrap(), c) {
            (Ok(()), Err(Error::Conflict)) => (&finance, &contracts),
            (Err(Error::Conflict), Ok(())) => (&contracts, &finance),
            _ => panic!("expected exactly one claim"),
        }
    });
    assert!(matches!(
        openlastro_postgres::bootstrap::initialize(&env::var("OL_TEST_A").unwrap(), "test", "test"),
        Err(openlastro_postgres::bootstrap::Failure::NonEmptyDatabase)
    ));
    pool.claim("alias", first).unwrap();
    pool.claim("b", second).unwrap();
    assert!(matches!(pool.reconnect("a", second), Err(Error::Conflict)));
    let mut db = pool.reconnect("a", first).unwrap();
    db.batch_execute(
        "CREATE TABLE public.samples(id integer);
        INSERT INTO public.samples VALUES (1);
        WITH marker AS (INSERT INTO openlastro.schema_deployments VALUES
        (gen_random_uuid(),gen_random_uuid(),'expected',now()) RETURNING id)
        UPDATE openlastro.database_identity SET head_id=(SELECT id FROM marker)",
    )
    .unwrap();
    assert!(matches!(pool.reconnect("a", first), Err(Error::Conflict)));
    let marker = db
        .query_one(
            "SELECT id::text,schema_version_id::text FROM openlastro.schema_deployments",
            &[],
        )
        .unwrap();
    let mut restored = Binding {
        head: Some((marker.get(0), marker.get(1), "expected")),
        ..*first
    };
    pool.reconnect("a", &restored).unwrap();
    restored.head = Some((marker.get(0), marker.get(1), "changed"));
    assert!(matches!(
        pool.reconnect("a", &restored),
        Err(Error::Conflict)
    ));
    assert!(
        pool.reconnect("b", second)
            .unwrap()
            .query_one("SELECT to_regclass('public.samples') IS NULL", &[])
            .unwrap()
            .get::<_, bool>(0)
    );
}
