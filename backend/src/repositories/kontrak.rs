use crate::entities::kontrak;
use sea_orm::*;

/// Repository kontrak kerja (migrasi 011). Kontrak tidak dihapus;
/// statusnya berubah (Berakhir/Diperpanjang/Dikonversi).
#[derive(Clone)]
pub struct KontrakRepository { db: DatabaseConnection }
impl KontrakRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }

    pub async fn list(&self, karyawan_id: Option<i32>, jenis: Option<&str>, status: Option<&str>) -> Result<Vec<kontrak::Model>, DbErr> {
        let mut q = kontrak::Entity::find();
        if let Some(k) = karyawan_id { q = q.filter(kontrak::Column::KaryawanId.eq(k)); }
        if let Some(j) = jenis { if !j.is_empty() { q = q.filter(kontrak::Column::Jenis.eq(j)); } }
        if let Some(s) = status { if !s.is_empty() { q = q.filter(kontrak::Column::Status.eq(s)); } }
        q.order_by_asc(kontrak::Column::Id).all(&self.db).await
    }
    pub async fn find_by_id(&self, id: i32) -> Result<Option<kontrak::Model>, DbErr> {
        kontrak::Entity::find_by_id(id).one(&self.db).await
    }
    /// Kontrak Berjalan yang tanggal selesainya <= batas (termasuk
    /// yang sudah lewat) — sumber widget pengingat dashboard.
    pub async fn list_segera_berakhir(&self, batas_tanggal: &str) -> Result<Vec<kontrak::Model>, DbErr> {
        kontrak::Entity::find()
            .filter(kontrak::Column::Status.eq("Berjalan"))
            .filter(kontrak::Column::TanggalSelesai.is_not_null())
            .filter(kontrak::Column::TanggalSelesai.lte(batas_tanggal))
            .order_by_asc(kontrak::Column::TanggalSelesai).all(&self.db).await
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn create(&self, karyawan_id: i32, jenis: &str, nomor: &str, mulai: &str, selesai: Option<&str>, percobaan: Option<i32>, gaji_snapshot: i64, jabatan_snapshot: &str, divisi_snapshot: &str, nama_snapshot: &str, sebelumnya_id: Option<i32>, catatan: Option<&str>, sekarang: &str) -> Result<kontrak::Model, DbErr> {
        kontrak::ActiveModel {
            karyawan_id: Set(karyawan_id), jenis: Set(jenis.to_string()),
            nomor_kontrak: Set(nomor.to_string()), tanggal_mulai: Set(mulai.to_string()),
            tanggal_selesai: Set(selesai.map(|s| s.to_string())),
            masa_percobaan_bulan: Set(percobaan), gaji_pokok_snapshot: Set(gaji_snapshot),
            jabatan_snapshot: Set(Some(jabatan_snapshot.to_string())),
            divisi_snapshot: Set(Some(divisi_snapshot.to_string())),
            nama_snapshot: Set(Some(nama_snapshot.to_string())),
            status: Set("Berjalan".to_string()), kontrak_sebelumnya_id: Set(sebelumnya_id),
            kompensasi_snapshot: Set(None), catatan: Set(catatan.map(|s| s.to_string())),
            dibuat_pada: Set(sekarang.to_string()), diubah_pada: Set(sekarang.to_string()),
            ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn update_status(&self, id: i32, status: &str, kompensasi: Option<i64>, diubah_pada: &str) -> Result<Option<kontrak::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: kontrak::ActiveModel = m.into();
        a.status = Set(status.to_string());
        if kompensasi.is_some() { a.kompensasi_snapshot = Set(kompensasi); }
        a.diubah_pada = Set(diubah_pada.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
}
