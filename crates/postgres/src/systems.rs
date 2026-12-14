use crate::{
    access::{Error, Identity},
    destination::{self, Binding, Destinations},
};
use openlastro_domain::Name;
use postgres::{Client, Transaction};

pub struct System {
    pub id: String,
    pub name: String,
}

pub fn visible(
    db: &mut Client,
    actor: &Identity,
    filter: Option<&str>,
) -> Result<Vec<System>, Error> {
    let rows=db.query("SELECT s.id::text,s.name FROM catalog.systems s
        WHERE s.status='active' AND ($2::text IS NULL OR s.id::text=$2)
        AND EXISTS (SELECT FROM catalog.effective_permissions p
        WHERE p.object_id=s.id AND p.client_id::text=$1 AND p.code IN ('discover_system','manage_system'))
        ORDER BY s.name",&[&actor.client,&filter])?;
    if filter.is_some() && rows.is_empty() {
        db.execute(
            "INSERT INTO audit.audit_events(client_id,credential_id,action,outcome)
            VALUES ($1::text::uuid,$2::text::uuid,'describe_system','denied')",
            &[&actor.client, &actor.credential],
        )?;
        return Err(Error::Hidden);
    }
    Ok(rows
        .into_iter()
        .map(|r| System {
            id: r.get(0),
            name: r.get(1),
        })
        .collect())
}

fn authorize(tx: &mut Transaction<'_>, actor: &Identity) -> Result<Option<String>, Error> {
    Ok(tx
        .query_opt(
            "SELECT p.object_id::text FROM catalog.effective_permissions p
        JOIN catalog.credentials c ON c.client_id=p.client_id
        WHERE c.id::text=$1 AND c.client_id::text=$2 AND c.revoked_at IS NULL
        AND (c.expires_at IS NULL OR c.expires_at>clock_timestamp())
        AND p.code='administer' AND p.grantable LIMIT 1",
            &[&actor.credential, &actor.client],
        )?
        .map(|r| r.get(0)))
}

fn event(
    tx: &mut Transaction<'_>,
    actor: &Identity,
    id: Option<&str>,
    outcome: &str,
) -> Result<(), Error> {
    tx.execute(
        "INSERT INTO audit.audit_events(client_id,credential_id,object_id,action,outcome)
        VALUES ($1::text::uuid,$2::text::uuid,$3::text::uuid,'register_system',$4)",
        &[&actor.client, &actor.credential, &id, &outcome],
    )?;
    Ok(())
}

/// Persist a reservation first. Only an exact retry may resume a pending claim.
/// An active binding must never initialize a replacement database.
pub fn register(
    db: &mut Client,
    targets: &Destinations,
    actor: &Identity,
    name: &str,
    alias: &str,
) -> Result<System, Error> {
    let mut tx = db.transaction()?;
    tx.batch_execute("SELECT pg_catalog.pg_advisory_xact_lock(68277636)")?;
    let Some(root) = authorize(&mut tx, actor)? else {
        event(&mut tx, actor, None, "denied")?;
        tx.commit()?;
        return Err(Error::Hidden);
    };
    if Name::parse(name).is_none() || !targets.contains(alias) {
        return Err(Error::Invalid);
    }
    let existing = tx.query_opt(
        "SELECT s.id::text,d.id::text,s.status,s.name,d.connection_ref
        FROM catalog.systems s JOIN catalog.databases d ON d.system_id=s.id
        WHERE s.name=$1 OR d.connection_ref=$2 LIMIT 1",
        &[&name, &alias],
    )?;
    let (id, database) = if let Some(row) = existing {
        if row.get::<_, &str>(2) != "pending"
            || row.get::<_, &str>(3) != name
            || row.get::<_, &str>(4) != alias
        {
            return Err(Error::Conflict);
        }
        (row.get::<_, String>(0), row.get::<_, String>(1))
    } else {
        let row=tx.query_one("WITH s AS (
            INSERT INTO catalog.objects(id,kind,parent_id) VALUES(gen_random_uuid(),'system',$1::text::uuid) RETURNING id
        ), d AS (
            INSERT INTO catalog.objects(id,kind,parent_id) SELECT gen_random_uuid(),'database',id FROM s RETURNING id
        ) SELECT s.id::text,d.id::text FROM s,d",&[&root])?;
        let id: String = row.get(0);
        let database: String = row.get(1);
        tx.execute("INSERT INTO catalog.systems(id,installation_id,name) VALUES($1::text::uuid,$2::text::uuid,$3)",&[&id,&root,&name])?;
        tx.execute("INSERT INTO catalog.databases(id,system_id,connection_ref) VALUES($1::text::uuid,$2::text::uuid,$3)",&[&database,&id,&alias])?;
        (id, database)
    };
    tx.commit()?;
    let binding = Binding {
        installation: &root,
        system: &id,
        database: &database,
        head: None,
    };
    let mut tx = db.transaction()?;
    if tx
        .query_opt(
            "SELECT id FROM catalog.systems WHERE id::text=$1 AND status='pending' FOR UPDATE",
            &[&id],
        )?
        .is_none()
    {
        return Err(Error::Conflict);
    }
    if authorize(&mut tx, actor)?.as_ref() != Some(&root) {
        event(&mut tx, actor, None, "denied")?;
        tx.commit()?;
        return Err(Error::Hidden);
    }
    if let Err(e) = targets
        .claim(alias, &binding)
        .and_then(|()| targets.reconnect(alias, &binding))
    {
        event(&mut tx, actor, Some(&id), "failed")?;
        tx.commit()?;
        return Err(match e {
            destination::Error::Storage => Error::Storage,
            _ => Error::Conflict,
        });
    }
    tx.execute(
        "UPDATE catalog.systems SET status='active' WHERE id::text=$1",
        &[&id],
    )?;
    tx.execute("INSERT INTO catalog.permissions(principal_id,action_id,object_id,object_kind,grantable,granted_by)
        SELECT $1::text::uuid,id,$2::text::uuid,'system',true,$1::text::uuid FROM catalog.actions WHERE code='manage_system'",
        &[&actor.client,&id])?;
    event(&mut tx, actor, Some(&id), "success")?;
    tx.commit()?;
    Ok(System {
        id,
        name: name.to_owned(),
    })
}
