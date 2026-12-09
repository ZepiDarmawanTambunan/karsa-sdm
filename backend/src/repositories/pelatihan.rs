use crate::entities::pelatihan;
use sea_orm::*;

/// Repository pelatihan & sertifikasi (migrasi 021).
#[derive(Clone)]
pub struct PelatihanRepository { db: DatabaseConnection }
impl PelatihanRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }

    pub async fn list(&self, karyawan_id: Option<i32>) -> Result<Vec<pelatihan::Model>, DbErr> {
        let mut q = pelatihan::Entity::find();
        if let Some(k) = karyawan_id { q = q.filter(pelatihan::Column::KaryawanId.eq(k)); }
        q.order_by_desc(pelatihan::Column::TanggalMulai).order_by_desc(pelatihan::Column::Id).all(&self.db).await
    }
    pub async fn find(&self, id: i32) -> Result<Option<pelatihan::Model>, DbErr> {
        pelatihan::Entity::find_by_id(id).one(&self.db).await
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn create(&self, karyawan_id: i32, nama: &str, penyelenggara: &str, mulai: &str, selesai: &str, nomor: Option<&str>, berlaku: Option<&str>, keterangan: Option<&str>, sekarang: &str) -> Result<pelatihan::Model, DbErr> {
        pelatihan::ActiveModel {
            karyawan_id: Set(karyawan_id), nama_pelatihan: Set(nama.to_string()),
            penyelenggara: Set(penyelenggara.to_string()),
            tanggal_mulai: Set(mulai.to_string()), tanggal_selesai: Set(selesai.to_string()),
            nomor_sertifikat: Set(nomor.map(|s| s.to_string())),
            berlaku_sampai: Set(berlaku.map(|s| s.to_string())),
            keterangan: Set(keterangan.map(|s| s.to_string())),
            dibuat_pada: Set(sekarang.to_string()), diubah_pada: Set(sekarang.to_string()),
            ..Default::default()
        }.insert(&self.db).await
    }
    #[allow(clippy::too_many_arguments)]
    pub async fn update(&self, id: i32, nama: &str, penyelenggara: &str, mulai: &str, selesai: &str, nomor: Option<&str>, berlaku: Option<&str>, keterangan: Option<&str>, sekarang: &str) -> Result<Option<pelatihan::Model>, DbErr> {
        let Some(m) = self.find(id).await? else { return Ok(None) };
        let mut a: pelatihan::ActiveModel = m.into();
        a.nama_pelatihan = Set(nama.to_string());
        a.penyelenggara = Set(penyelenggara.to_string());
        a.tanggal_mulai = Set(mulai.to_string());
        a.tanggal_selesai = Set(selesai.to_string());
        a.nomor_sertifikat = Set(nomor.map(|s| s.to_string()));
        a.berlaku_sampai = Set(berlaku.map(|s| s.to_string()));
        a.keterangan = Set(keterangan.map(|s| s.to_string()));
        a.diubah_pada = Set(sekarang.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
    /// Semua pelatihan yang punya tanggal berlaku_sampai (untuk
    /// widget sertifikat mendekati kedaluwarsa di dashboard).
    pub async fn list_berlaku(&self) -> Result<Vec<pelatihan::Model>, DbErr> {
        pelatihan::Entity::find()
            .filter(pelatihan::Column::BerlakuSampai.is_not_null())
            .order_by_asc(pelatihan::Column::BerlakuSampai).all(&self.db).await
    }
}
