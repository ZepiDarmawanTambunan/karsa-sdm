use crate::entities::{kasbon, kasbon_pembayaran, kategori_klaim, klaim};
use sea_orm::*;

/// Repository kategori klaim, klaim, kasbon & pembayarannya
/// (migrasi 016). Klaim mengikuti alur persetujuan berjenjang;
/// kasbon tidak dihapus (status AKTIF/LUNAS/DIBATALKAN).
#[derive(Clone)]
pub struct KlaimRepository { db: DatabaseConnection }
impl KlaimRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }

    // ---------- Kategori klaim ----------
    pub async fn list_kategori(&self, hanya_aktif: bool) -> Result<Vec<kategori_klaim::Model>, DbErr> {
        let mut q = kategori_klaim::Entity::find();
        if hanya_aktif { q = q.filter(kategori_klaim::Column::Aktif.eq(true)); }
        q.order_by_asc(kategori_klaim::Column::Nama).all(&self.db).await
    }
    pub async fn find_kategori(&self, id: i32) -> Result<Option<kategori_klaim::Model>, DbErr> {
        kategori_klaim::Entity::find_by_id(id).one(&self.db).await
    }
    pub async fn find_kategori_nama(&self, nama: &str) -> Result<Option<kategori_klaim::Model>, DbErr> {
        kategori_klaim::Entity::find().filter(kategori_klaim::Column::Nama.eq(nama)).one(&self.db).await
    }
    pub async fn create_kategori(&self, nama: &str, sekarang: &str) -> Result<kategori_klaim::Model, DbErr> {
        kategori_klaim::ActiveModel {
            nama: Set(nama.to_string()), aktif: Set(true),
            dibuat_pada: Set(sekarang.to_string()), ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn set_kategori_aktif(&self, id: i32, aktif: bool) -> Result<Option<kategori_klaim::Model>, DbErr> {
        let Some(m) = self.find_kategori(id).await? else { return Ok(None) };
        let mut a: kategori_klaim::ActiveModel = m.into();
        a.aktif = Set(aktif);
        Ok(Some(a.update(&self.db).await?))
    }

    // ---------- Klaim ----------
    pub async fn list_klaim(&self, karyawan_id: Option<i32>, status: Option<&str>) -> Result<Vec<klaim::Model>, DbErr> {
        let mut q = klaim::Entity::find();
        if let Some(k) = karyawan_id { q = q.filter(klaim::Column::KaryawanId.eq(k)); }
        if let Some(s) = status { if !s.is_empty() { q = q.filter(klaim::Column::Status.eq(s)); } }
        q.order_by_asc(klaim::Column::Id).all(&self.db).await
    }
    pub async fn find_klaim(&self, id: i32) -> Result<Option<klaim::Model>, DbErr> {
        klaim::Entity::find_by_id(id).one(&self.db).await
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn create_klaim(&self, karyawan_id: i32, kategori_id: Option<i32>, kategori_snapshot: &str, tanggal: &str, nominal: i64, keterangan: Option<&str>, status_awal: &str, nama_snapshot: &str, divisi_snapshot: &str, sekarang: &str) -> Result<klaim::Model, DbErr> {
        klaim::ActiveModel {
            karyawan_id: Set(karyawan_id), kategori_id: Set(kategori_id),
            kategori_snapshot: Set(kategori_snapshot.to_string()),
            tanggal: Set(tanggal.to_string()), nominal: Set(nominal),
            keterangan: Set(keterangan.map(|s| s.to_string())),
            status: Set(status_awal.to_string()),
            masuk_payroll: Set(false), payroll_id: Set(None),
            nama_snapshot: Set(Some(nama_snapshot.to_string())),
            divisi_snapshot: Set(Some(divisi_snapshot.to_string())),
            dibuat_pada: Set(sekarang.to_string()), diubah_pada: Set(sekarang.to_string()),
            ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn update_status_klaim(&self, id: i32, status: &str, sekarang: &str) -> Result<Option<klaim::Model>, DbErr> {
        let Some(m) = self.find_klaim(id).await? else { return Ok(None) };
        let mut a: klaim::ActiveModel = m.into();
        a.status = Set(status.to_string());
        a.diubah_pada = Set(sekarang.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
    /// Klaim DISETUJUI milik karyawan dengan tanggal dalam periode
    /// (YYYY-MM) yang belum masuk payroll — sumber komponen
    /// reimbursement payroll (non-kena-pajak).
    pub async fn list_disetujui_belum_payroll(&self, karyawan_id: i32, periode: &str) -> Result<Vec<klaim::Model>, DbErr> {
        klaim::Entity::find()
            .filter(klaim::Column::KaryawanId.eq(karyawan_id))
            .filter(klaim::Column::Status.eq("Disetujui"))
            .filter(klaim::Column::MasukPayroll.eq(false))
            .filter(klaim::Column::Tanggal.like(format!("{periode}%")))
            .order_by_asc(klaim::Column::Id).all(&self.db).await
    }
    pub async fn tandai_masuk_payroll(&self, id: i32, payroll_id: i32, sekarang: &str) -> Result<(), DbErr> {
        let Some(m) = self.find_klaim(id).await? else { return Ok(()) };
        let mut a: klaim::ActiveModel = m.into();
        a.masuk_payroll = Set(true);
        a.payroll_id = Set(Some(payroll_id));
        a.diubah_pada = Set(sekarang.to_string());
        a.update(&self.db).await?;
        Ok(())
    }
    /// Lepaskan semua klaim dari satu baris payroll (dipakai saat
    /// baris itu dihitung ulang oleh generate): klaim kembali
    /// "belum masuk payroll" agar dapat terpilih lagi.
    pub async fn lepaskan_payroll(&self, payroll_id: i32, sekarang: &str) -> Result<(), DbErr> {
        let rows = klaim::Entity::find()
            .filter(klaim::Column::PayrollId.eq(payroll_id)).all(&self.db).await?;
        for m in rows {
            let mut a: klaim::ActiveModel = m.into();
            a.masuk_payroll = Set(false);
            a.payroll_id = Set(None);
            a.diubah_pada = Set(sekarang.to_string());
            a.update(&self.db).await?;
        }
        Ok(())
    }
    /// Hapus catatan pembayaran kasbon milik satu baris payroll
    /// (dipakai saat baris itu dihitung ulang): mengembalikan daftar
    /// id kasbon yang terdampak agar statusnya dapat disegarkan.
    pub async fn hapus_pembayaran_payroll(&self, payroll_id: i32) -> Result<Vec<i32>, DbErr> {
        let rows = kasbon_pembayaran::Entity::find()
            .filter(kasbon_pembayaran::Column::PayrollId.eq(payroll_id)).all(&self.db).await?;
        let mut ids: Vec<i32> = rows.iter().map(|r| r.kasbon_id).collect();
        ids.sort_unstable();
        ids.dedup();
        kasbon_pembayaran::Entity::delete_many()
            .filter(kasbon_pembayaran::Column::PayrollId.eq(payroll_id)).exec(&self.db).await?;
        Ok(ids)
    }
    pub async fn count_menunggu(&self) -> Result<u64, DbErr> {
        klaim::Entity::find()
            .filter(klaim::Column::Status.is_in(["MENUNGGU_ATASAN", "MENUNGGU_HR"]))
            .count(&self.db).await
    }

    // ---------- Kasbon ----------
    pub async fn list_kasbon(&self, karyawan_id: Option<i32>, status: Option<&str>) -> Result<Vec<kasbon::Model>, DbErr> {
        let mut q = kasbon::Entity::find();
        if let Some(k) = karyawan_id { q = q.filter(kasbon::Column::KaryawanId.eq(k)); }
        if let Some(s) = status { if !s.is_empty() { q = q.filter(kasbon::Column::Status.eq(s)); } }
        q.order_by_asc(kasbon::Column::Id).all(&self.db).await
    }
    pub async fn find_kasbon(&self, id: i32) -> Result<Option<kasbon::Model>, DbErr> {
        kasbon::Entity::find_by_id(id).one(&self.db).await
    }
    pub async fn list_kasbon_aktif_karyawan(&self, karyawan_id: i32) -> Result<Vec<kasbon::Model>, DbErr> {
        kasbon::Entity::find()
            .filter(kasbon::Column::KaryawanId.eq(karyawan_id))
            .filter(kasbon::Column::Status.eq("AKTIF"))
            .order_by_asc(kasbon::Column::Id).all(&self.db).await
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn create_kasbon(&self, karyawan_id: i32, tanggal: &str, nominal: i64, cicilan: i64, keterangan: Option<&str>, nama_snapshot: &str, divisi_snapshot: &str, sekarang: &str) -> Result<kasbon::Model, DbErr> {
        kasbon::ActiveModel {
            karyawan_id: Set(karyawan_id), tanggal: Set(tanggal.to_string()),
            nominal: Set(nominal), cicilan_per_bulan: Set(cicilan),
            status: Set("AKTIF".to_string()),
            keterangan: Set(keterangan.map(|s| s.to_string())),
            nama_snapshot: Set(Some(nama_snapshot.to_string())),
            divisi_snapshot: Set(Some(divisi_snapshot.to_string())),
            dibuat_pada: Set(sekarang.to_string()), diubah_pada: Set(sekarang.to_string()),
            ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn update_kasbon(&self, id: i32, cicilan: i64, keterangan: Option<&str>, sekarang: &str) -> Result<Option<kasbon::Model>, DbErr> {
        let Some(m) = self.find_kasbon(id).await? else { return Ok(None) };
        let mut a: kasbon::ActiveModel = m.into();
        a.cicilan_per_bulan = Set(cicilan);
        a.keterangan = Set(keterangan.map(|s| s.to_string()));
        a.diubah_pada = Set(sekarang.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
    pub async fn set_status_kasbon(&self, id: i32, status: &str, sekarang: &str) -> Result<Option<kasbon::Model>, DbErr> {
        let Some(m) = self.find_kasbon(id).await? else { return Ok(None) };
        let mut a: kasbon::ActiveModel = m.into();
        a.status = Set(status.to_string());
        a.diubah_pada = Set(sekarang.to_string());
        Ok(Some(a.update(&self.db).await?))
    }

    // ---------- Pembayaran kasbon ----------
    pub async fn list_pembayaran(&self, kasbon_id: i32) -> Result<Vec<kasbon_pembayaran::Model>, DbErr> {
        kasbon_pembayaran::Entity::find()
            .filter(kasbon_pembayaran::Column::KasbonId.eq(kasbon_id))
            .order_by_asc(kasbon_pembayaran::Column::Id).all(&self.db).await
    }
    pub async fn total_terbayar(&self, kasbon_id: i32) -> Result<i64, DbErr> {
        let rows = self.list_pembayaran(kasbon_id).await?;
        Ok(rows.iter().map(|r| r.nominal).sum())
    }
    pub async fn pembayaran_untuk_payroll(&self, kasbon_id: i32, payroll_id: i32) -> Result<Option<kasbon_pembayaran::Model>, DbErr> {
        kasbon_pembayaran::Entity::find()
            .filter(kasbon_pembayaran::Column::KasbonId.eq(kasbon_id))
            .filter(kasbon_pembayaran::Column::PayrollId.eq(payroll_id))
            .one(&self.db).await
    }
    pub async fn catat_pembayaran(&self, kasbon_id: i32, payroll_id: i32, nominal: i64, sekarang: &str) -> Result<kasbon_pembayaran::Model, DbErr> {
        kasbon_pembayaran::ActiveModel {
            kasbon_id: Set(kasbon_id), payroll_id: Set(payroll_id),
            nominal: Set(nominal), dibuat_pada: Set(sekarang.to_string()),
            ..Default::default()
        }.insert(&self.db).await
    }
}
