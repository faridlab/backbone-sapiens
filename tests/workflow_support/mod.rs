//! A module over a fresh database whose workflow runs are watched: a trigger copies the row of a
//! run each time it is written, so a test sees what the run held at every step, not only at the end.

use backbone_outbox::OutboxRecord;
use backbone_sapiens::SapiensModule;
use backbone_testing::{TestDatabase, TestDb};
use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

static DB: TestDb = TestDb::new(&["tests/fixtures/organization_stub", "migrations"]);

pub type BoxError = Box<dyn std::error::Error + Send + Sync>;
pub type TestResult = Result<(), BoxError>;

/// The stored password of every user here; no run may hold it.
pub const HASH: &str = "$argon2id$v=19$m=19456,t=2,p=1$bm9uY2U$c2FsdA";

const WATCH_RUNS: &str = "
    CREATE TABLE public.run_history (
        seq bigserial, run uuid, workflow text, status text, step text, held text);
    CREATE FUNCTION public.keep_run() RETURNS trigger LANGUAGE plpgsql AS $$
    BEGIN
        INSERT INTO public.run_history (run, workflow, status, step, held)
        VALUES (NEW.id, NEW.workflow, NEW.status::text, NEW.current_step, NEW::text);
        RETURN NEW;
    END $$;
    CREATE TRIGGER keep_run AFTER INSERT OR UPDATE ON sapiens.bb_workflow_instances
        FOR EACH ROW EXECUTE FUNCTION public.keep_run();";

pub struct Runs {
    db: TestDatabase,
    pub module: SapiensModule,
    unit: Uuid,
}

impl Runs {
    /// # Errors
    /// A database or build error.
    pub async fn new() -> Result<Self, BoxError> {
        // Nothing listens there: mails fail and are logged, and the runs go on.
        std::env::set_var("SMTP_HOST", "127.0.0.1");
        std::env::set_var("SMTP_PORT", "1");
        let db = DB.fresh().await?;
        backbone_sapiens::domain::event::declared::migrate_outbox(db.pool()).await?;
        let unit = Uuid::new_v4();
        sqlx::query("INSERT INTO organization.org_units (id, kind) VALUES ($1, 'company')")
            .bind(unit)
            .execute(db.pool())
            .await?;
        sqlx::raw_sql(WATCH_RUNS).execute(db.pool()).await?;
        let module = SapiensModule::builder()
            .with_database(db.pool().clone())
            .build()?;
        Ok(Self { db, module, unit })
    }

    pub fn pool(&self) -> &PgPool {
        self.db.pool()
    }

    /// A user named `name` with the address `<name>@runs.example`.
    ///
    /// # Errors
    /// A database error.
    pub async fn user(&self, name: &str) -> Result<Uuid, BoxError> {
        Ok(sqlx::query_scalar(
            "INSERT INTO users (username, email, password_hash, status, email_verified) \
             VALUES ($1, $1 || '@runs.example', $2, 'active', TRUE) RETURNING id",
        )
        .bind(name)
        .bind(HASH)
        .fetch_one(self.pool())
        .await?)
    }

    /// A user who holds the role `ADMIN`.
    ///
    /// # Errors
    /// A database error.
    pub async fn admin(&self, name: &str) -> Result<Uuid, BoxError> {
        let user = self.user(name).await?;
        self.grant(user, "ADMIN").await?;
        Ok(user)
    }

    /// Give `user` the role `role`, which is made when there is none.
    ///
    /// # Errors
    /// A database error.
    pub async fn grant(&self, user: Uuid, role: &str) -> TestResult {
        sqlx::query(
            "INSERT INTO roles (name) SELECT $1 WHERE NOT EXISTS (SELECT 1 FROM roles WHERE name = $1)",
        )
        .bind(role)
        .execute(self.pool())
        .await?;
        sqlx::query(
            "INSERT INTO user_roles (user_id, role_id) SELECT $1, id FROM roles WHERE name = $2",
        )
        .bind(user)
        .bind(role)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Give `user` 150 roles that carry no power, more than one page of a list holds.
    ///
    /// # Errors
    /// A database error.
    #[allow(
        dead_code,
        reason = "each test file compiles this module, and not every one needs many roles"
    )]
    pub async fn grant_many(&self, user: Uuid) -> TestResult {
        sqlx::query(
            "WITH made AS (INSERT INTO roles (name) \
                SELECT 'R_' || chr(65 + n / 26) || chr(65 + n % 26) FROM generate_series(0, 149) n RETURNING id) \
             INSERT INTO user_roles (user_id, role_id) SELECT $1, id FROM made",
        )
        .bind(user)
        .execute(self.pool())
        .await?;
        Ok(())
    }

    /// Deliver `event` to the engine, which runs what it starts or wakes as far as it goes.
    /// Answers the event's id, which names the run it started.
    ///
    /// # Errors
    /// An engine error.
    pub async fn deliver(&self, event: &str, payload: Value) -> Result<Uuid, BoxError> {
        let id = Uuid::new_v4();
        self.module
            .background_tasks()
            .deliver(OutboxRecord {
                id,
                event_type: event.into(),
                aggregate_type: "Test".into(),
                aggregate_id: Uuid::new_v4().to_string(),
                company_id: Uuid::nil(),
                org_unit_id: Some(self.unit),
                payload,
                occurred_at: chrono::Utc::now(),
                correlation_id: None,
                causation_id: None,
                version: 1,
            })
            .await?;
        Ok(id)
    }

    /// Let the wait of every waiting run end now.
    ///
    /// # Errors
    /// An engine or database error.
    pub async fn time_out(&self) -> TestResult {
        sqlx::query(
            "UPDATE sapiens.bb_workflow_instances SET wait_due_at = now() - interval '1 minute' \
             WHERE status = 'waiting'",
        )
        .execute(self.pool())
        .await?;
        self.module.background_tasks().timer_sweep().await?;
        Ok(())
    }

    /// Where the run that `event` started stands: its status, and its step and last error for a
    /// failed assertion to show.
    ///
    /// # Errors
    /// A database error.
    pub async fn state(&self, event: Uuid) -> Result<(String, String), BoxError> {
        Ok(sqlx::query_as(
            "SELECT status::text, concat(current_step, ': ', last_error) \
             FROM sapiens.bb_workflow_instances WHERE trigger_event_id = $1",
        )
        .bind(event)
        .fetch_one(self.pool())
        .await?)
    }
}
