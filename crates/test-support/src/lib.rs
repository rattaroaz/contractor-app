//! Fixtures: fake clock, deterministic IDs, and a migrated temp database.

use std::path::PathBuf;

use ca_core_domain::{ActorContext, ActorId, CompanyId, DeterministicIdGen, DeviceId, IdGen, UserId};
use ca_storage_core::{Clock, FakeClock, Hlc};
use ca_storage_sqlite::{CompanyRow, Db, SqliteUnitOfWork, migrate, persist_install_meta};
use tempfile::TempDir;

/// Seeded temporary database.
pub struct TempDb {
    /// Keep the directory alive.
    pub dir: TempDir,
    /// Database path.
    pub path: PathBuf,
    /// Open handle.
    pub db: Db,
    /// Fake clock.
    pub clock: FakeClock,
    /// Company id.
    pub company_id: CompanyId,
    /// Device id.
    pub device_id: DeviceId,
    /// Admin user id.
    pub user_id: UserId,
}

impl TempDb {
    /// Create, migrate, and seed one company, one device, and one local admin.
    pub fn seeded() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("app.sqlite");
        let mut db = Db::open(&path).expect("open");
        migrate(db.conn_mut(), &path).expect("migrate");

        let clock = FakeClock::new(1_798_000_000_000);
        let mut ids = DeterministicIdGen::new();
        let company_id = CompanyId::from_uuid(ids.next_v7(clock.now_ms()).as_uuid());
        let device_id = DeviceId::from_uuid(ids.next_v7(clock.now_ms()).as_uuid());
        let user_id = UserId::from_uuid(ids.next_v7(clock.now_ms()).as_uuid());

        db.conn()
            .execute(
                "INSERT INTO devices (id, label, platform, created_at, last_seen_at) VALUES (?1, 'test', 'linux', '2026-12-19T00:00:00.000Z', '2026-12-19T00:00:00.000Z')",
                [device_id.to_canonical()],
            )
            .expect("device");

        let actor = ActorContext::human(
            ActorId::from_entity(ca_core_domain::EntityId::from_uuid(user_id.as_uuid())),
            company_id,
            device_id,
        );
        let hlc = Hlc::new(clock.now_ms(), 0, device_id).expect("hlc");
        persist_install_meta(db.conn(), &device_id.to_canonical(), &hlc).expect("meta");

        let mut uow = SqliteUnitOfWork::begin(db.conn_mut(), actor.clone(), &clock).expect("uow");
        uow.insert_company(&CompanyRow {
            id: company_id.to_canonical(),
            name: "Seed Co".into(),
            legal_name: Some("Seed Co LLC".into()),
            default_currency: "USD".into(),
            time_zone: "America/Phoenix".into(),
            row_version: 1,
            hlc_ts: String::new(),
            deleted_at: None,
            approval_status: "approved".into(),
        })
        .expect("company");
        uow.tx()
            .execute(
                "INSERT INTO local_users (
                    id, company_id, display_name, role, device_id, hlc_ts, row_version,
                    created_at, updated_at, actor_type, actor_id, approval_status
                ) VALUES (?1, ?2, 'Admin', 'admin', ?3, ?4, 1, '2026-12-19T00:00:00.000Z', '2026-12-19T00:00:00.000Z', 'human', ?1, 'approved')",
                rusqlite::params![
                    user_id.to_canonical(),
                    company_id.to_canonical(),
                    device_id.to_canonical(),
                    hlc.encode(),
                ],
            )
            .expect("user");
        uow.tx()
            .execute(
                "INSERT INTO number_sequences (company_id, sequence_name, prefix, next_value, padding)
                 VALUES (?1, 'estimate', 'E-', 1, 4), (?1, 'invoice', 'I-', 1, 4)",
                [company_id.to_canonical()],
            )
            .expect("sequences");
        let mut n = 0u32;
        let mut ids = || {
            n += 1;
            format!("00000000-0000-7000-8000-{:012}", 1000 + n)
        };
        ca_storage_sqlite::seed_company_defaults(&mut uow, &mut ids).expect("crm defaults");
        uow.commit_owned().expect("commit seed");

        Self {
            dir,
            path,
            db,
            clock,
            company_id,
            device_id,
            user_id,
        }
    }

    /// Human actor for the seeded admin.
    pub fn human(&self) -> ActorContext {
        ActorContext::human(
            ActorId::parse(&self.user_id.to_canonical()).expect("actor"),
            self.company_id,
            self.device_id,
        )
    }
}
