use crate::entities::perjalanan_dinas;
use sea_orm::*;

#[derive(Clone)]
pub struct PerjalananRepository { db: DatabaseConnection }
impl PerjalananRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }

    /// Daftar pengajuan dengan filter opsional yang SUDAH divalidasi
    /// handler: status (enum), rentang tanggal_berangkat, karyawan.
    pub async fn list(&self, status: Option<&str>, dari: Option<&str>, sampai: Option<&str>, karyawan_id: Option<i32>) -> Result<Vec<perjalanan_dinas::Model>, DbErr> {
        let mut q = perjalanan_dinas::Entity::find();
        if let Some(s) = status { if !s.is_empty() { q = q.filter(perjalanan_dinas::Column::Status.eq(s)); } }
        if let Some(d) = dari { if !d.is_empty() { q = q.filter(perjalanan_dinas::Column::TanggalBerangkat.gte(d)); } }
        if let Some(s) = sampai { if !s.is_empty() { q = q.filter(perjalanan_dinas::Column::TanggalBerangkat.lte(s)); } }
        if let Some(k) = karyawan_id { q = q.filter(perjalanan_dinas::Column::KaryawanId.eq(k)); }
        q.order_by_asc(perjalanan_dinas::Column::Id).all(&self.db).await
    }
    pub async fn find_by_id(&self, id: i32) -> Result<Option<perjalanan_dinas::Model>, DbErr> {
        perjalanan_dinas::Entity::find_by_id(id).one(&self.db).await
    }
    /// Buat pengajuan perjalanan dinas DENGAN snapshot nama/divisi/
    /// jabatan karyawan saat pengajuan dibuat (migrasi 006) dan
    /// total_biaya yang sudah dihitung Service.
    #[allow(clippy::too_many_arguments)]
    pub async fn create(&self, karyawan_id: i32, tujuan: &str, keperluan: &str, berangkat: &str, kembali: &str, biaya_transport: i64, biaya_penginapan: i64, uang_harian: i64, total_biaya: i64, nama_snapshot: &str, divisi_snapshot: &str, jabatan_snapshot: &str, dibuat_pada: &str, status_awal: &str) -> Result<perjalanan_dinas::Model, DbErr> {
        perjalanan_dinas::ActiveModel {
            karyawan_id: Set(karyawan_id), tujuan: Set(tujuan.to_string()),
            keperluan: Set(keperluan.to_string()),
            tanggal_berangkat: Set(berangkat.to_string()), tanggal_kembali: Set(kembali.to_string()),
            biaya_transport: Set(biaya_transport), biaya_penginapan: Set(biaya_penginapan),
            uang_harian: Set(uang_harian), total_biaya: Set(total_biaya),
            status: Set(status_awal.to_string()),
            nama_snapshot: Set(Some(nama_snapshot.to_string())),
            divisi_snapshot: Set(Some(divisi_snapshot.to_string())),
            jabatan_snapshot: Set(Some(jabatan_snapshot.to_string())),
            dibuat_pada: Set(dibuat_pada.to_string()),
            ..Default::default()
        }.insert(&self.db).await
    }
    /// Pengajuan DISETUJUI milik satu karyawan, kecuali satu id —
    /// dipakai service saat membersihkan absensi "Dinas": tanggal
    /// yang masih dicakup salah satu pengajuan ini barisnya
    /// dipertahankan (penandanya dialihkan), bukan dihapus.
    pub async fn list_disetujui_karyawan(&self, karyawan_id: i32, kecuali_id: i32) -> Result<Vec<perjalanan_dinas::Model>, DbErr> {
        perjalanan_dinas::Entity::find()
            .filter(perjalanan_dinas::Column::KaryawanId.eq(karyawan_id))
            .filter(perjalanan_dinas::Column::Status.eq("Disetujui"))
            .filter(perjalanan_dinas::Column::Id.ne(kecuali_id))
            .order_by_asc(perjalanan_dinas::Column::Id).all(&self.db).await
    }
    pub async fn update_status(&self, id: i32, status: &str) -> Result<Option<perjalanan_dinas::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: perjalanan_dinas::ActiveModel = m.into();
        a.status = Set(status.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
    /// Jumlah pengajuan yang masih menunggu di tingkat mana pun.
    pub async fn count_menunggu(&self) -> Result<u64, DbErr> {
        perjalanan_dinas::Entity::find()
            .filter(perjalanan_dinas::Column::Status.is_in(["MENUNGGU_ATASAN", "MENUNGGU_HR", "Menunggu"]))
            .count(&self.db).await
    }
}
