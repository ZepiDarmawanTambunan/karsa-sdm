use crate::entities::{karyawan_komponen, komponen_gaji};
use crate::models::KomponenGajiInput;
use sea_orm::*;

/// Repository komponen gaji + penugasannya (migrasi 008).
/// Komponen & penugasan TIDAK dihapus — dinonaktifkan.
#[derive(Clone)]
pub struct KomponenRepository { db: DatabaseConnection }
impl KomponenRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }

    pub async fn list(&self, hanya_aktif: bool) -> Result<Vec<komponen_gaji::Model>, DbErr> {
        let mut q = komponen_gaji::Entity::find();
        if hanya_aktif { q = q.filter(komponen_gaji::Column::Aktif.eq(true)); }
        q.order_by_asc(komponen_gaji::Column::Id).all(&self.db).await
    }
    pub async fn find_by_id(&self, id: i32) -> Result<Option<komponen_gaji::Model>, DbErr> {
        komponen_gaji::Entity::find_by_id(id).one(&self.db).await
    }
    pub async fn find_by_nama(&self, nama: &str) -> Result<Option<komponen_gaji::Model>, DbErr> {
        komponen_gaji::Entity::find().filter(komponen_gaji::Column::Nama.eq(nama)).one(&self.db).await
    }
    pub async fn create(&self, i: &KomponenGajiInput, dibuat_pada: &str) -> Result<komponen_gaji::Model, DbErr> {
        komponen_gaji::ActiveModel {
            nama: Set(i.nama.clone()), jenis: Set(i.jenis.clone()), basis: Set(i.basis.clone()),
            nilai_persen: Set(i.nilai_persen), nilai_nominal: Set(i.nilai_nominal),
            kena_pajak: Set(i.kena_pajak.unwrap_or(true)),
            masuk_dasar_bpjs: Set(i.masuk_dasar_bpjs.unwrap_or(false)),
            tetap: Set(i.tetap.unwrap_or(false)),
            aktif: Set(true), dibuat_pada: Set(dibuat_pada.to_string()),
            ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn update(&self, id: i32, i: &KomponenGajiInput) -> Result<Option<komponen_gaji::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: komponen_gaji::ActiveModel = m.into();
        a.nama = Set(i.nama.clone()); a.jenis = Set(i.jenis.clone()); a.basis = Set(i.basis.clone());
        a.nilai_persen = Set(i.nilai_persen); a.nilai_nominal = Set(i.nilai_nominal);
        if let Some(v) = i.kena_pajak { a.kena_pajak = Set(v); }
        if let Some(v) = i.masuk_dasar_bpjs { a.masuk_dasar_bpjs = Set(v); }
        if let Some(v) = i.tetap { a.tetap = Set(v); }
        // Form edit lengkap (ronde pelengkapan): status aktif dapat
        // diubah sekalian lewat PUT; kosong = tidak diubah.
        if let Some(v) = i.aktif { a.aktif = Set(v); }
        Ok(Some(a.update(&self.db).await?))
    }
    pub async fn set_aktif(&self, id: i32, aktif: bool) -> Result<Option<komponen_gaji::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: komponen_gaji::ActiveModel = m.into();
        a.aktif = Set(aktif);
        Ok(Some(a.update(&self.db).await?))
    }

    // ---------- Penugasan per karyawan ----------
    pub async fn list_penugasan(&self, karyawan_id: i32) -> Result<Vec<karyawan_komponen::Model>, DbErr> {
        karyawan_komponen::Entity::find()
            .filter(karyawan_komponen::Column::KaryawanId.eq(karyawan_id))
            .order_by_asc(karyawan_komponen::Column::Id).all(&self.db).await
    }
    pub async fn find_penugasan(&self, karyawan_id: i32, komponen_id: i32) -> Result<Option<karyawan_komponen::Model>, DbErr> {
        karyawan_komponen::Entity::find()
            .filter(karyawan_komponen::Column::KaryawanId.eq(karyawan_id))
            .filter(karyawan_komponen::Column::KomponenId.eq(komponen_id))
            .one(&self.db).await
    }
    /// Upsert penugasan: bila sudah ada (termasuk yang nonaktif),
    /// perbarui override-nya dan aktifkan kembali.
    pub async fn upsert_penugasan(&self, karyawan_id: i32, komponen_id: i32, persen_override: Option<f64>, nominal_override: Option<i64>) -> Result<karyawan_komponen::Model, DbErr> {
        if let Some(m) = self.find_penugasan(karyawan_id, komponen_id).await? {
            let mut a: karyawan_komponen::ActiveModel = m.into();
            a.nilai_persen_override = Set(persen_override);
            a.nilai_nominal_override = Set(nominal_override);
            a.aktif = Set(true);
            return a.update(&self.db).await;
        }
        karyawan_komponen::ActiveModel {
            karyawan_id: Set(karyawan_id), komponen_id: Set(komponen_id),
            nilai_persen_override: Set(persen_override), nilai_nominal_override: Set(nominal_override),
            aktif: Set(true), ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn set_penugasan_aktif(&self, id: i32, aktif: bool) -> Result<Option<karyawan_komponen::Model>, DbErr> {
        let Some(m) = karyawan_komponen::Entity::find_by_id(id).one(&self.db).await? else { return Ok(None) };
        let mut a: karyawan_komponen::ActiveModel = m.into();
        a.aktif = Set(aktif);
        Ok(Some(a.update(&self.db).await?))
    }
}
