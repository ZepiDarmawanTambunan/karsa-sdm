use crate::entities::payroll;
use sea_orm::*;

#[derive(Clone)]
pub struct PayrollRepository { db: DatabaseConnection }
impl PayrollRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }
    pub async fn list(&self, periode: Option<&str>) -> Result<Vec<payroll::Model>, DbErr> {
        let mut q = payroll::Entity::find();
        if let Some(p) = periode { if !p.is_empty() { q = q.filter(payroll::Column::Periode.eq(p)); } }
        q.order_by_asc(payroll::Column::Id).all(&self.db).await
    }
    pub async fn find_by_id(&self, id: i32) -> Result<Option<payroll::Model>, DbErr> {
        payroll::Entity::find_by_id(id).one(&self.db).await
    }
    pub async fn exists(&self, karyawan_id: i32, periode: &str) -> Result<bool, DbErr> {
        Ok(payroll::Entity::find()
            .filter(payroll::Column::KaryawanId.eq(karyawan_id))
            .filter(payroll::Column::Periode.eq(periode)).count(&self.db).await? > 0)
    }
    /// Buat baris payroll: seluruh komponen angka adalah NILAI SALINAN
    /// hasil hitung saat generate (tidak pernah dihitung ulang dari gaji
    /// master saat dibaca), dan nama/divisi/jabatan disimpan sebagai
    /// snapshot teks (migrasi 002).
    #[allow(clippy::too_many_arguments)]
    pub async fn create(&self, karyawan_id: i32, periode: &str, gaji_pokok: i64, tunjangan: i64, bpjs_kes: i64, bpjs_tk: i64, pph21: i64, gaji_bersih: i64, nama_snapshot: &str, divisi_snapshot: &str, jabatan_snapshot: &str) -> Result<payroll::Model, DbErr> {
        payroll::ActiveModel {
            karyawan_id: Set(karyawan_id), periode: Set(periode.to_string()), gaji_pokok: Set(gaji_pokok),
            tunjangan: Set(tunjangan), bpjs_kesehatan: Set(bpjs_kes), bpjs_ketenagakerjaan: Set(bpjs_tk),
            pph21: Set(pph21), gaji_bersih: Set(gaji_bersih), status: Set("Proses".to_string()),
            nama_snapshot: Set(Some(nama_snapshot.to_string())), divisi_snapshot: Set(Some(divisi_snapshot.to_string())),
            jabatan_snapshot: Set(Some(jabatan_snapshot.to_string())), ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn update_status(&self, id: i32, status: &str) -> Result<Option<payroll::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: payroll::ActiveModel = m.into();
        a.status = Set(status.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
}
