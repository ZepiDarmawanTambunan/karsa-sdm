use crate::entities::{hari_libur, jenis_cuti, saldo_cuti};
use sea_orm::*;

/// Repository kalender libur, master jenis cuti, dan saldo cuti
/// (migrasi 010). Hari libur & jenis cuti dinonaktifkan, bukan
/// dihapus.
#[derive(Clone)]
pub struct KalenderRepository { db: DatabaseConnection }
impl KalenderRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }

    // ---------- Hari libur ----------
    pub async fn list_libur(&self, tahun: Option<i32>, hanya_aktif: bool) -> Result<Vec<hari_libur::Model>, DbErr> {
        let mut q = hari_libur::Entity::find();
        if hanya_aktif { q = q.filter(hari_libur::Column::Aktif.eq(true)); }
        if let Some(t) = tahun { q = q.filter(hari_libur::Column::Tanggal.like(format!("{t}%"))); }
        q.order_by_asc(hari_libur::Column::Tanggal).all(&self.db).await
    }
    pub async fn find_libur_by_id(&self, id: i32) -> Result<Option<hari_libur::Model>, DbErr> {
        hari_libur::Entity::find_by_id(id).one(&self.db).await
    }
    pub async fn find_libur_tanggal(&self, tanggal: &str) -> Result<Option<hari_libur::Model>, DbErr> {
        hari_libur::Entity::find()
            .filter(hari_libur::Column::Tanggal.eq(tanggal))
            .filter(hari_libur::Column::Aktif.eq(true))
            .one(&self.db).await
    }
    pub async fn create_libur(&self, tanggal: &str, nama: &str, jenis: &str, sumber: Option<&str>) -> Result<hari_libur::Model, DbErr> {
        self.create_libur_flag(tanggal, nama, jenis, sumber, true).await
    }
    pub async fn create_libur_flag(&self, tanggal: &str, nama: &str, jenis: &str, sumber: Option<&str>, lembur_berlaku: bool) -> Result<hari_libur::Model, DbErr> {
        hari_libur::ActiveModel {
            tanggal: Set(tanggal.to_string()), nama: Set(nama.to_string()),
            jenis: Set(jenis.to_string()), sumber: Set(sumber.map(|s| s.to_string())),
            aktif: Set(true), lembur_berlaku: Set(lembur_berlaku), ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn update_libur(&self, id: i32, tanggal: &str, nama: &str, jenis: &str, sumber: Option<&str>) -> Result<Option<hari_libur::Model>, DbErr> {
        let Some(m) = self.find_libur_by_id(id).await? else { return Ok(None) };
        let mut a: hari_libur::ActiveModel = m.into();
        a.tanggal = Set(tanggal.to_string()); a.nama = Set(nama.to_string());
        a.jenis = Set(jenis.to_string()); a.sumber = Set(sumber.map(|s| s.to_string()));
        Ok(Some(a.update(&self.db).await?))
    }
    /// Tetapkan flag lembur_berlaku satu hari libur (migrasi 024):
    /// false = perusahaan menetapkan hari itu BUKAN hari lembur.
    pub async fn set_libur_lembur_berlaku(&self, id: i32, berlaku: bool) -> Result<Option<hari_libur::Model>, DbErr> {
        let Some(m) = self.find_libur_by_id(id).await? else { return Ok(None) };
        let mut a: hari_libur::ActiveModel = m.into();
        a.lembur_berlaku = Set(berlaku);
        Ok(Some(a.update(&self.db).await?))
    }
    pub async fn set_libur_aktif(&self, id: i32, aktif: bool) -> Result<Option<hari_libur::Model>, DbErr> {
        let Some(m) = self.find_libur_by_id(id).await? else { return Ok(None) };
        let mut a: hari_libur::ActiveModel = m.into();
        a.aktif = Set(aktif);
        Ok(Some(a.update(&self.db).await?))
    }

    // ---------- Jenis cuti (master data) ----------
    pub async fn list_jenis(&self, hanya_aktif: bool) -> Result<Vec<jenis_cuti::Model>, DbErr> {
        let mut q = jenis_cuti::Entity::find();
        if hanya_aktif { q = q.filter(jenis_cuti::Column::Aktif.eq(true)); }
        q.order_by_asc(jenis_cuti::Column::Urutan).order_by_asc(jenis_cuti::Column::Id).all(&self.db).await
    }
    pub async fn find_jenis_by_id(&self, id: i32) -> Result<Option<jenis_cuti::Model>, DbErr> {
        jenis_cuti::Entity::find_by_id(id).one(&self.db).await
    }
    pub async fn find_jenis_by_kode(&self, kode: &str) -> Result<Option<jenis_cuti::Model>, DbErr> {
        jenis_cuti::Entity::find().filter(jenis_cuti::Column::Kode.eq(kode)).one(&self.db).await
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn insert_jenis(&self, kode: &str, nama: &str, kuota_hari: Option<f64>, satuan_kuota: &str, berbayar: bool, butuh_lampiran: bool, kategori_lampiran: Option<&str>, khusus_gender: Option<&str>, pengurang_kuota_tahunan: bool, urutan: i32) -> Result<jenis_cuti::Model, DbErr> {
        jenis_cuti::ActiveModel {
            kode: Set(kode.to_string()), nama: Set(nama.to_string()),
            kuota_hari: Set(kuota_hari), satuan_kuota: Set(satuan_kuota.to_string()),
            berbayar: Set(berbayar), butuh_lampiran: Set(butuh_lampiran),
            kategori_lampiran: Set(kategori_lampiran.map(|s| s.to_string())),
            khusus_gender: Set(khusus_gender.map(|s| s.to_string())),
            pengurang_kuota_tahunan: Set(pengurang_kuota_tahunan),
            aktif: Set(true), urutan: Set(urutan), ..Default::default()
        }.insert(&self.db).await
    }

    // ---------- Saldo cuti ----------
    pub async fn find_saldo(&self, karyawan_id: i32, jenis_cuti_id: i32, tahun: i32) -> Result<Option<saldo_cuti::Model>, DbErr> {
        saldo_cuti::Entity::find()
            .filter(saldo_cuti::Column::KaryawanId.eq(karyawan_id))
            .filter(saldo_cuti::Column::JenisCutiId.eq(jenis_cuti_id))
            .filter(saldo_cuti::Column::Tahun.eq(tahun))
            .one(&self.db).await
    }
    pub async fn list_saldo_karyawan(&self, karyawan_id: i32, tahun: i32) -> Result<Vec<saldo_cuti::Model>, DbErr> {
        saldo_cuti::Entity::find()
            .filter(saldo_cuti::Column::KaryawanId.eq(karyawan_id))
            .filter(saldo_cuti::Column::Tahun.eq(tahun))
            .order_by_asc(saldo_cuti::Column::JenisCutiId).all(&self.db).await
    }
    pub async fn buat_saldo(&self, karyawan_id: i32, jenis_cuti_id: i32, tahun: i32, kuota_awal: f64, dibawa: f64) -> Result<saldo_cuti::Model, DbErr> {
        saldo_cuti::ActiveModel {
            karyawan_id: Set(karyawan_id), jenis_cuti_id: Set(jenis_cuti_id), tahun: Set(tahun),
            kuota_awal: Set(kuota_awal), dibawa: Set(dibawa), terpakai: Set(0.0),
            ..Default::default()
        }.insert(&self.db).await
    }
    /// Tambah/kurangi terpakai (konsumsi saat persetujuan final;
    /// pengembalian saat status final dibatalkan ke depan — idempoten
    /// dijaga pemanggil lewat flag saldo_dikonsumsi di baris cuti).
    pub async fn tambah_terpakai(&self, saldo_id: i32, delta: f64) -> Result<(), DbErr> {
        let Some(m) = saldo_cuti::Entity::find_by_id(saldo_id).one(&self.db).await? else { return Ok(()) };
        let mut a: saldo_cuti::ActiveModel = m.clone().into();
        a.terpakai = Set((m.terpakai + delta).max(0.0));
        a.update(&self.db).await?;
        Ok(())
    }
}
