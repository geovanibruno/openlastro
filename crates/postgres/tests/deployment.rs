use openlastro_postgres::{
    access::{self, Error, Operation},
    apply::apply,
    bootstrap,
    destination::Destinations,
    plans::plan,
    systems,
};
use postgres::{Client, NoTls};
use std::env;

#[test]
#[ignore = "requires a disposable catalog and an empty destination"]
fn recover_without_replay() {
    let url = env::var("OL_TEST_URL").unwrap();
    let target = env::var("OL_TEST_A").unwrap();
    let token = bootstrap::initialize(&url, "sample", "owner").unwrap();
    let mut db = Client::connect(&url, NoTls).unwrap();
    let actor = access::execute(&mut db, &token, Operation::Discover)
        .unwrap()
        .identity;
    let targets = Destinations::new([("approved".into(), target.clone())]).unwrap();
    let id = systems::register(&mut db, &targets, &actor, "finance", "approved")
        .unwrap()
        .id;
    let input=br#"{"changes":[
        {"create_table":{"name":"accounts","columns":[{"name":"code","type":"text"},{"name":"branch","type":"integer"}],
            "keys":[{"kind":"primary","columns":["code","branch"]}]}},
        {"create_table":{"name":"transactions","columns":[{"name":"code","type":"text"},{"name":"branch","type":"integer"},
            {"name":"note","type":"text","nullable":true},{"name":"amount","type":"decimal","precision":18,"scale":2}],
            "checks":[{"column":"amount","operator":"gt","value":0}],
            "relationships":[{"columns":["code","branch"],"target_table":"accounts","target_key":"key_1"}],
            "indexes":[{"columns":[{"column":"code"},{"column":"branch","direction":"DESC"}]}]}}
    ]}"#;
    let first = plan(&mut db, &actor, &id, input).unwrap();
    let stale = plan(&mut db, &actor, &id, input).unwrap();
    let run = |db: &mut Client, p: &serde_json::Value| {
        apply(db, &targets, &actor, &id, p["plan_id"].as_str().unwrap())
    };
    db.batch_execute("ALTER TABLE catalog.tables ADD CONSTRAINT simulate_failure CHECK(false)")
        .unwrap();
    assert!(matches!(run(&mut db, &first), Err(Error::Storage)));
    let mut local = Client::connect(&target, NoTls).unwrap();
    local
        .batch_execute("INSERT INTO data.accounts(code,branch) VALUES('a',1)")
        .unwrap();
    assert!(
        local
            .batch_execute("INSERT INTO data.transactions(code,branch,amount) VALUES('a',2,1)")
            .is_err()
    );
    db.batch_execute("ALTER TABLE catalog.tables DROP CONSTRAINT simulate_failure")
        .unwrap();
    assert_eq!(run(&mut db, &first).unwrap()["recovered"], true);
    assert_eq!(
        db.query_one("SELECT count(*) FROM catalog.relationship_columns", &[])
            .unwrap()
            .get::<_, i64>(0),
        2
    );
    assert!(matches!(run(&mut db, &stale), Err(Error::Conflict)));
    let retire = plan(
        &mut db,
        &actor,
        &id,
        br#"{"changes":[{"retire_column":{"table":"transactions","column":"note"}}]}"#,
    )
    .unwrap();
    assert_eq!(run(&mut db, &retire).unwrap()["version"], 2);
    let third=plan(&mut db,&actor,&id,br#"{"changes":[{"create_table":{"name":"categories","columns":[{"name":"label","type":"text"}]}}]}"#).unwrap();
    local.batch_execute("DO $$ DECLARE ix text; BEGIN SELECT indexrelid::regclass::text INTO STRICT ix FROM pg_index WHERE indrelid='data.transactions'::regclass AND NOT indisunique; EXECUTE 'DROP INDEX '||ix; END $$").unwrap();
    assert!(matches!(run(&mut db, &third), Err(Error::Conflict)));
}
