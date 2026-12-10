use crate::entities::dokumen;
use sea_orm::*;

#[derive(Clone)]
pub struct DokumenRepository { db: DatabaseConnection }
impl DokumenRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }

    #[allow(clippy::too_many_arguments)]
    pub async fn create(&self, pemilik_tipe: &str, pemilik_id: i32, kategori: &str, nama_asli: &str, nama_simpan: &str, mime: &str, ukuran: i64, diupload_oleh_id: i32, pengunggah_snapshot: &str, dibuat_pada: &str) -> Result<dokumen::Model, DbErr> {
        dokumen::ActiveModel {
            pemilik_tipe: Set(pemilik_tipe.to_string()), pemilik_id: Set(pemilik_id),
            kategori: Set(kategori.to_string()), nama_asli: Set(nama_asli.to_string()),
            nama_simpan: Set(nama_simpan.to_string()), mime: Set(mime.to_string()),
            ukuran: Set(ukuran), diupload_oleh_id: Set(diupload_oleh_id),
            pengunggah_snapshot: Set(pengunggah_snapshot.to_string()),
            aktif: Set(true), dibuat_pada: Set(dibuat_pada.to_string()),
            ..Default::default()
        }.insert(&self.db).await
    }

    /// Daftar dokumen AKTIF milik satu pemilik, urut id.
    pub async fn list_aktif_by_pemilik(&self, pemilik_tipe: &str, pemilik_id: i32) -> Result<Vec<dokumen::Model>, DbErr> {
        dokumen::Entity::find()
            .filter(dokumen::Column::PemilikTipe.eq(pemilik_tipe))
            .filter(dokumen::Column::PemilikId.eq(pemilik_id))
            .filter(dokumen::Column::Aktif.eq(true))
            .order_by_asc(dokumen::Column::Id).all(&self.db).await
    }

    /// Semua dokumen satu pemilik termasuk yang terarsip — hanya
    /// untuk Admin HR (dokumen arsip tidak terlihat peran lain).
    pub async fn list_semua_by_pemilik(&self, pemilik_tipe: &str, pemilik_id: i32) -> Result<Vec<dokumen::Model>, DbErr> {
        dokumen::Entity::find()
            .filter(dokumen::Column::PemilikTipe.eq(pemilik_tipe))
            .filter(dokumen::Column::PemilikId.eq(pemilik_id))
            .order_by_asc(dokumen::Column::Id).all(&self.db).await
    }

    pub async fn find_by_id(&self, id: i32) -> Result<Option<dokumen::Model>, DbErr> {
        dokumen::Entity::find_by_id(id).one(&self.db).await
    }

    /// Arsipkan dokumen (aktif=false). Berkas fisik & metadata tetap.
    pub async fn arsip(&self, id: i32) -> Result<Option<dokumen::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: dokumen::ActiveModel = m.into();
        a.aktif = Set(false);
        Ok(Some(a.update(&self.db).await?))
    }

    /// Pulihkan dokumen arsip (aktif=true).
    pub async fn pulihkan(&self, id: i32) -> Result<Option<dokumen::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: dokumen::ActiveModel = m.into();
        a.aktif = Set(true);
        Ok(Some(a.update(&self.db).await?))
    }

    /// Jumlah lampiran AKTIF sebuah cuti dengan kategori lampiran
    /// (Surat Dokter / Bukti Lainnya) — syarat persetujuan cuti sakit
    /// lebih dari 1 hari.
    pub async fn hitung_lampiran_cuti(&self, cuti_id: i32) -> Result<u64, DbErr> {
        dokumen::Entity::find()
            .filter(dokumen::Column::PemilikTipe.eq("CUTI"))
            .filter(dokumen::Column::PemilikId.eq(cuti_id))
            .filter(dokumen::Column::Aktif.eq(true))
            .filter(dokumen::Column::Kategori.is_in(["Surat Dokter", "Bukti Lainnya"]))
            .count(&self.db).await
    }
}
