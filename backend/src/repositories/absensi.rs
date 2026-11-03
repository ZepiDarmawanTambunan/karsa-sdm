use crate::entities::absensi;
use sea_orm::*;

#[derive(Clone)]
pub struct AbsensiRepository { db: DatabaseConnection }
impl AbsensiRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }
    pub async fn list(&self, tanggal: Option<&str>, karyawan_id: Option<i32>) -> Result<Vec<absensi::Model>, DbErr> {
        let mut q = absensi::Entity::find();
        if let Some(t) = tanggal { if !t.is_empty() { q = q.filter(absensi::Column::Tanggal.eq(t)); } }
        if let Some(k) = karyawan_id { q = q.filter(absensi::Column::KaryawanId.eq(k)); }
        q.order_by_asc(absensi::Column::Tanggal).order_by_asc(absensi::Column::Id).all(&self.db).await
    }
    pub async fn list_between(&self, dari: &str, sampai: &str) -> Result<Vec<absensi::Model>, DbErr> {
        absensi::Entity::find()
            .filter(absensi::Column::Tanggal.gte(dari))
            .filter(absensi::Column::Tanggal.lte(sampai))
            .order_by_asc(absensi::Column::Tanggal).all(&self.db).await
    }
    pub async fn find_by_karyawan_tanggal(&self, karyawan_id: i32, tanggal: &str) -> Result<Option<absensi::Model>, DbErr> {
        absensi::Entity::find()
            .filter(absensi::Column::KaryawanId.eq(karyawan_id))
            .filter(absensi::Column::Tanggal.eq(tanggal)).one(&self.db).await
    }
    pub async fn create(&self, karyawan_id: i32, tanggal: &str, jam_masuk: Option<String>, jam_keluar: Option<String>, status: &str, lembur_jam: f64) -> Result<absensi::Model, DbErr> {
        absensi::ActiveModel {
            karyawan_id: Set(karyawan_id), tanggal: Set(tanggal.to_string()),
            jam_masuk: Set(jam_masuk), jam_keluar: Set(jam_keluar),
            status: Set(status.to_string()), lembur_jam: Set(lembur_jam), ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn checkout(&self, id: i32, jam_keluar: &str) -> Result<absensi::Model, DbErr> {
        let m = absensi::Entity::find_by_id(id).one(&self.db).await?.expect("absensi ada");
        let mut a: absensi::ActiveModel = m.into();
        a.jam_keluar = Set(Some(jam_keluar.to_string()));
        a.update(&self.db).await
    }
    pub async fn count_on(&self, tanggal: &str, statuses: &[&str]) -> Result<u64, DbErr> {
        let mut cond = Condition::any();
        for s in statuses { cond = cond.add(absensi::Column::Status.eq(*s)); }
        absensi::Entity::find().filter(absensi::Column::Tanggal.eq(tanggal)).filter(cond).count(&self.db).await
    }
}
