use openlastro_postgres::{
    access::{self, Error, Operation},
    apply::apply,
    bootstrap,
    destination::Destinations,
    plans::plan,
    records, systems,
};
use postgres::{Client, NoTls};
use serde_json::{Value, json};
use std::env;

#[test]
#[ignore = "requires disposable databases and a separate data role"]
fn atomic_history() {
    let url = env::var("OL_TEST_URL").unwrap();
    let target = env::var("OL_TEST_A").unwrap();
    let data = env::var("OL_DATA_TEST").unwrap();
    let token = bootstrap::initialize(&url, "sample", "owner").unwrap();
    let mut db = Client::connect(&url, NoTls).unwrap();
    let actor = access::execute(&mut db, &token, Operation::Discover)
        .unwrap()
        .identity;
    let targets = Destinations::new([("test".into(), target.clone())])
        .unwrap()
        .with_runtime([("test".into(), data)])
        .unwrap();
    let id = systems::register(&mut db, &targets, &actor, "finance", "test")
        .unwrap()
        .id;
    let p=plan(&mut db,&actor,&id,br#"{"changes":[{"create_table":{"name":"transactions","columns":[{"name":"amount","type":"decimal","precision":18,"scale":2},{"name":"label","type":"text"}]}}]}"#).unwrap();
    apply(
        &mut db,
        &targets,
        &actor,
        &id,
        p["plan_id"].as_str().unwrap(),
    )
    .unwrap();
    systems::grant(&mut db,&actor,&id,&json!({"client_id":actor.client,"tables":[{"name":"transactions","read":["amount","label"],"write":["amount","label"],"history":true}]})).unwrap();
    let actor = access::execute(&mut db, &token, Operation::Discover)
        .unwrap()
        .identity;
    let exec =
        |db: &mut Client, op: &str, v: &Value| records::execute(db, &targets, &actor, &id, op, v);
    let mut local = Client::connect(&target, NoTls).unwrap();
    let insert = json!({"key":"purchase","operations":[{"table":"transactions","op":"insert","values":{"amount":"10.20","label":"a"}}]});
    local
        .batch_execute(
            "ALTER TABLE openlastro.record_history ADD CONSTRAINT fail_history CHECK(false)",
        )
        .unwrap();
    assert!(exec(&mut db, "batch", &insert).is_err());
    assert_eq!(
        local
            .query_one("SELECT count(*) FROM data.transactions", &[])
            .unwrap()
            .get::<_, i64>(0),
        0
    );
    local
        .batch_execute("ALTER TABLE openlastro.record_history DROP CONSTRAINT fail_history")
        .unwrap();
    let receipt = exec(&mut db, "batch", &insert).unwrap();
    assert_eq!(exec(&mut db, "batch", &insert).unwrap(), receipt);
    let record = &receipt["records"][0]["id"];
    let change = json!({"table":"transactions","op":"update","id":record,"version":1,"values":{"label":"b"}});
    let bad = json!({"key":"bad","operations":[change,change]});
    assert!(matches!(exec(&mut db, "batch", &bad), Err(Error::Conflict)));
    let update = json!({"key":"edit","operations":[change]});
    let mut second = Client::connect(&url, NoTls).unwrap();
    let race = std::thread::scope(|scope| {
        let other = scope.spawn(|| {
            exec(
                &mut second,
                "batch",
                &json!({"key":"second","operations":[change]}),
            )
        });
        [exec(&mut db, "batch", &update), other.join().unwrap()]
    });
    assert_eq!(race.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        race.iter()
            .filter(|r| matches!(r, Err(Error::Conflict)))
            .count(),
        1
    );
    assert!(matches!(
        exec(
            &mut db,
            "batch",
            &json!({"key":"stale","operations":[change]})
        ),
        Err(Error::Conflict)
    ));
    let query = json!({"table":"transactions","columns":["amount","label"],"filter":{"column":"label","op":"eq","value":"b"}});
    let rows = exec(&mut db, "query", &query).unwrap();
    assert_eq!(rows["rows"][0]["amount"], "10.20");
    let reader = systems::client(&mut db, &actor, "limited").unwrap();
    systems::grant(&mut db,&actor,&id,&json!({"client_id":reader["client_id"],"tables":[{"name":"transactions","read":["label"]}]})).unwrap();
    let limited = access::execute(
        &mut db,
        reader["token"].as_str().unwrap(),
        Operation::Discover,
    )
    .unwrap()
    .identity;
    let history = json!({"table":"transactions","id":record});
    for (action, input) in [("query", &query), ("history", &history)] {
        assert!(matches!(
            records::execute(&mut db, &targets, &limited, &id, action, input),
            Err(Error::Hidden)
        ));
    }
    exec(&mut db,"batch",&json!({"key":"remove","operations":[{"table":"transactions","op":"delete","id":record,"version":2}]})).unwrap();
    let events = exec(&mut db, "history", &history).unwrap();
    assert_eq!(events["events"].as_array().unwrap().len(), 3);
    assert_eq!(events["events"][1]["before"]["label"], "a");
    assert_eq!(events["events"][1]["after"]["label"], "b");
    assert_eq!(events["events"][2]["client_id"], actor.client);
    let mut two = insert.clone();
    two["key"] = json!("two");
    two["operations"] = json!([insert["operations"][0], insert["operations"][0]]);
    exec(&mut db, "batch", &two).unwrap();
    let mut page =
        json!({"table":"transactions","columns":["label"],"limit":1,"sort":[{"column":"label"}]});
    let first = exec(&mut db, "query", &page).unwrap();
    page["cursor"] = first["cursor"].clone();
    let second = exec(&mut db, "query", &page).unwrap();
    assert_ne!(first["rows"][0]["_ol_id"], second["rows"][0]["_ol_id"]);
    page["limit"] = json!(2);
    assert!(matches!(exec(&mut db, "query", &page), Err(Error::Invalid)));
    assert!(matches!(
        exec(
            &mut db,
            "batch",
            &json!({"key":"two","operations":[change]})
        ),
        Err(Error::Conflict)
    ));
}
