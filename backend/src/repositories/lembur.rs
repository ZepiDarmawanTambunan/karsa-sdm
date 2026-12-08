use crate::entities::{lembur, lembur_segm};
use sea_orm::*;

/// Repository lembur + segmen hitungnya (migrasi 009). Lembur tidak
/// dihapus (DELETE → 405 di handler); status berubah lewat alur
/// persetujuan berjenjang.
#[derive(Clone)]
pub struct LemburRepository { db: DatabaseConnection }
impl LemburRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }

    pub async fn list(&self, karyawan_id: Option<i32>, status: Option<&str>, periode: Option<&str>) -> Result<Vec<lembur::Model>, DbErr> {
        let mut q = lembur::Entity::find();
        if let Some(k) = karyawan_id { q = q.filter(lembur::Column::KaryawanId.eq(k)); }
        if let Some(s) = status { if !s.is_empty() { q = q.filter(lembur::Column::Status.eq(s)); } }
        if let Some(p) = periode { if !p.is_empty() { q = q.filter(lembur::Column::Tanggal.like(format!("{p}%"))); } }
        q.order_by_asc(lembur::Column::Id).all(&self.db).await
    }
    pub async fn find_by_id(&self, id: i32) -> Result<Option<lembur::Model>, DbErr> {
        lembur::Entity::find_by_id(id).one(&self.db).await
    }
    pub async fn list_segmen(&self, lembur_id: i32) -> Result<Vec<lembur_segm::Model>, DbErr> {
        lembur_segm::Entity::find()
            .filter(lembur_segm::Column::LemburId.eq(lembur_id))
            .order_by_asc(lembur_segm::Column::Urutan).all(&self.db).await
    }
    /// Lembur DISETUJUI milik karyawan dalam satu periode (YYYY-MM)
    /// yang belum masuk payroll — sumber komponen OTOMATIS payroll.
    pub async fn list_disetujui_belum_payroll(&self, karyawan_id: i32, periode: &str) -> Result<Vec<lembur::Model>, DbErr> {
        lembur::Entity::find()
            .filter(lembur::Column::KaryawanId.eq(karyawan_id))
            .filter(lembur::Column::Status.eq("Disetujui"))
            .filter(lembur::Column::MasukPayroll.eq(false))
            .filter(lembur::Column::Tanggal.like(format!("{periode}%")))
            .order_by_asc(lembur::Column::Id).all(&self.db).await
    }
    /// Total jam lembur Disetujui + menunggu dalam rentang tanggal
    /// (untuk peringatan batas mingguan saat persetujuan).
    pub async fn total_jam_rentang(&self, karyawan_id: i32, dari: &str, sampai: &str, kecuali_id: Option<i32>) -> Result<f64, DbErr> {
        let mut q = lembur::Entity::find()
            .filter(lembur::Column::KaryawanId.eq(karyawan_id))
            .filter(lembur::Column::Tanggal.gte(dari))
            .filter(lembur::Column::Tanggal.lte(sampai))
            .filter(lembur::Column::Status.ne("Ditolak"))
            .filter(lembur::Column::Status.ne("Dibatalkan"));
        if let Some(id) = kecuali_id { q = q.filter(lembur::Column::Id.ne(id)); }
        let rows = q.all(&self.db).await?;
        Ok(rows.iter().map(|r| r.total_jam).sum())
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn create(&self, karyawan_id: i32, tanggal: &str, jam_mulai: &str, jam_selesai: &str, jenis: &str, alasan: &str, status_awal: &str, total_jam: f64, upah_sejam: i64, dasar_upah: i64, total_upah: i64, pola: Option<&str>, segmen: &[(f64, f64, i64)], nama_snapshot: &str, divisi_snapshot: &str, sekarang: &str) -> Result<lembur::Model, DbErr> {
        let m = lembur::ActiveModel {
            karyawan_id: Set(karyawan_id), tanggal: Set(tanggal.to_string()),
            jam_mulai: Set(jam_mulai.to_string()), jam_selesai: Set(jam_selesai.to_string()),
            jenis: Set(jenis.to_string()), alasan: Set(alasan.to_string()),
            status: Set(status_awal.to_string()), total_jam: Set(total_jam),
            upah_sejam_snapshot: Set(upah_sejam), dasar_upah_snapshot: Set(dasar_upah),
            total_upah: Set(total_upah), pola_snapshot: Set(pola.map(|s| s.to_string())),
            masuk_payroll: Set(false), payroll_id: Set(None),
            nama_snapshot: Set(Some(nama_snapshot.to_string())),
            divisi_snapshot: Set(Some(divisi_snapshot.to_string())),
            dibuat_pada: Set(sekarang.to_string()), diubah_pada: Set(sekarang.to_string()),
            ..Default::default()
        }.insert(&self.db).await?;
        self.ganti_segmen(m.id, segmen).await?;
        Ok(m)
    }
    /// Ganti seluruh segmen hitung (dipakai saat realisasi mengubah
    /// jam: segmen lama diganti hasil hitung ulang — segmen adalah
    /// turunan hitungan, bukan riwayat mandiri).
    pub async fn ganti_segmen(&self, lembur_id: i32, segmen: &[(f64, f64, i64)]) -> Result<(), DbErr> {
        lembur_segm::Entity::delete_many()
            .filter(lembur_segm::Column::LemburId.eq(lembur_id))
            .exec(&self.db).await?;
        for (i, (pengali, jam, jumlah)) in segmen.iter().enumerate() {
            lembur_segm::ActiveModel {
                lembur_id: Set(lembur_id), pengali: Set(*pengali), jam: Set(*jam),
                jumlah: Set(*jumlah), urutan: Set(i as i32 + 1), ..Default::default()
            }.insert(&self.db).await?;
        }
        Ok(())
    }
    pub async fn update_status(&self, id: i32, status: &str, diubah_pada: &str) -> Result<Option<lembur::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: lembur::ActiveModel = m.into();
        a.status = Set(status.to_string());
        a.diubah_pada = Set(diubah_pada.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
    /// Perbarui snapshot hitung setelah realisasi (jam aktual).
    pub async fn update_hitung(&self, id: i32, total_jam: f64, upah_sejam: i64, total_upah: i64, diubah_pada: &str) -> Result<Option<lembur::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: lembur::ActiveModel = m.into();
        a.total_jam = Set(total_jam);
        a.upah_sejam_snapshot = Set(upah_sejam);
        a.total_upah = Set(total_upah);
        a.diubah_pada = Set(diubah_pada.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
    pub async fn tandai_masuk_payroll(&self, id: i32, payroll_id: i32) -> Result<(), DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(()) };
        let mut a: lembur::ActiveModel = m.into();
        a.masuk_payroll = Set(true);
        a.payroll_id = Set(Some(payroll_id));
        a.update(&self.db).await?;
        Ok(())
    }
    pub async fn count_menunggu(&self) -> Result<u64, DbErr> {
        lembur::Entity::find()
            .filter(lembur::Column::Status.is_in(["MENUNGGU_ATASAN", "MENUNGGU_HR"]))
            .count(&self.db).await
    }
}
