use postgres::{Client, NoTls};

#[derive(Debug, PartialEq)]
pub enum Error {
    Conflict,
    Storage,
    Unapproved,
}

impl From<postgres::Error> for Error {
    fn from(_: postgres::Error) -> Self {
        Self::Storage
    }
}

/// Expected identity comes from the catalog, never from transport input.
pub struct Binding<'a> {
    pub installation: &'a str,
    pub system: &'a str,
    pub database: &'a str,
    pub head: Option<(&'a str, &'a str, &'a str)>,
}

pub struct Destinations {
    runtime: std::collections::HashMap<String, postgres::Config>,
    approved: std::collections::HashMap<String, postgres::Config>,
}

impl Destinations {
    pub fn new(entries: impl IntoIterator<Item = (String, String)>) -> Result<Self, Error> {
        let mut approved = std::collections::HashMap::new();
        for (alias, url) in entries {
            let config = url.parse::<postgres::Config>()?;
            if alias.is_empty()
                || !matches!(config.get_hosts(),[postgres::config::Host::Tcp(host)] if host=="127.0.0.1" || host=="::1")
                || !config.get_hostaddrs().is_empty()
                || config.get_dbname().is_none()
                || approved.insert(alias, config).is_some()
            {
                return Err(Error::Unapproved);
            }
        }
        Ok(Self {
            approved,
            runtime: Default::default(),
        })
    }

    pub fn with_runtime(
        mut self,
        entries: impl IntoIterator<Item = (String, String)>,
    ) -> Result<Self, Error> {
        self.runtime = Self::new(entries)?.approved;
        for (alias, cfg) in &self.runtime {
            let owner = self.approved.get(alias).ok_or(Error::Unapproved)?;
            if cfg.get_user().is_none()
                || cfg.get_user() == owner.get_user()
                || cfg.get_dbname() != owner.get_dbname()
                || cfg.get_ports() != owner.get_ports()
                || cfg.get_hosts() != owner.get_hosts()
            {
                return Err(Error::Unapproved);
            }
        }
        Ok(self)
    }
    pub(crate) fn runtime_role(&self, alias: &str) -> Option<&str> {
        self.runtime.get(alias)?.get_user()
    }
    pub(crate) fn records(&self, alias: &str) -> Result<Client, Error> {
        Ok(self
            .runtime
            .get(alias)
            .ok_or(Error::Unapproved)?
            .connect(NoTls)?)
    }
    pub fn contains(&self, alias: &str) -> bool {
        self.approved.contains_key(alias)
    }
    pub(crate) fn connect(&self, alias: &str) -> Result<Client, Error> {
        Ok(self
            .approved
            .get(alias)
            .ok_or(Error::Unapproved)?
            .connect(NoTls)?)
    }

    /// Serialize on the physical database even when two aliases point to it.
    pub fn claim(&self, alias: &str, binding: &Binding<'_>) -> Result<(), Error> {
        let mut db = self.connect(alias)?;
        let mut tx = db.transaction()?;
        tx.batch_execute(
            "SET LOCAL search_path=pg_catalog; SELECT pg_advisory_xact_lock(68277635)",
        )?;
        let empty: bool = tx
            .query_one(
                "SELECT NOT EXISTS (SELECT FROM pg_namespace
            WHERE nspname NOT IN ('pg_catalog','public','information_schema') AND nspname !~ '^pg_')
            AND NOT EXISTS (SELECT FROM pg_class WHERE relnamespace='public'::regnamespace)
            AND NOT EXISTS (SELECT FROM pg_proc WHERE pronamespace='public'::regnamespace)
            AND NOT EXISTS (SELECT FROM pg_type WHERE typnamespace='public'::regnamespace)
            AND NOT rolsuper AND NOT rolcreatedb AND NOT rolcreaterole
            AND has_database_privilege(current_database(),'CREATE')
            FROM pg_roles WHERE rolname=current_user",
                &[],
            )?
            .get(0);
        if empty && binding.head.is_none() {
            tx.batch_execute(super::SYSTEM_IDENTITY)?;
            tx.execute(
                "INSERT INTO openlastro.database_identity(installation_id,system_id,database_id)
                VALUES ($1::text::uuid,$2::text::uuid,$3::text::uuid)",
                &[&binding.installation, &binding.system, &binding.database],
            )?;
        } else if !tx
            .query_one("SELECT to_regnamespace('openlastro') IS NOT NULL", &[])?
            .get::<_, bool>(0)
        {
            return Err(Error::Conflict);
        }
        verify(&mut tx, binding)?;
        tx.commit()?;
        Ok(())
    }

    pub fn reconnect(&self, alias: &str, binding: &Binding<'_>) -> Result<Client, Error> {
        let mut db = self.connect(alias)?;
        let mut tx = db.transaction()?;
        verify(&mut tx, binding)?;
        tx.commit()?;
        Ok(db)
    }
}

fn verify(tx: &mut postgres::Transaction<'_>, binding: &Binding<'_>) -> Result<(), Error> {
    let matches:bool=tx.query_one("SELECT EXISTS (SELECT FROM openlastro.database_identity i
        LEFT JOIN openlastro.schema_deployments d ON i.head_id=d.id
        WHERE i.singleton AND i.installation_id::text=$1 AND i.system_id::text=$2 AND i.database_id::text=$3
        AND i.head_id::text IS NOT DISTINCT FROM $4 AND d.schema_version_id::text IS NOT DISTINCT FROM $5
        AND d.checksum IS NOT DISTINCT FROM $6)",&[&binding.installation,&binding.system,&binding.database,
            &binding.head.map(|h|h.0),&binding.head.map(|h|h.1),&binding.head.map(|h|h.2)])?.get(0);
    if !matches {
        return Err(Error::Conflict);
    }
    Ok(())
}
