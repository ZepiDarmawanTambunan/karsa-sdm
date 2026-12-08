use crate::entities::{parameter_sistem, ref_ptkp, ref_tarif_pasal17, ref_tarif_ter};
use sea_orm::*;

/// Repository parameter sistem berversi + tabel referensi pajak
/// (migrasi 007). Semua akses data parameter lewat sini.
#[derive(Clone)]
pub struct ParameterRepository { db: DatabaseConnection }
impl ParameterRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }

    /// Semua baris versi satu kunci, terbaru dulu (berlaku_mulai
    /// menurun, lalu id menurun) — elemen pertama yang berlaku_mulai
    /// <= tanggal acuan adalah nilai efektif pada tanggal itu.
    pub async fn list_versi(&self, kunci: &str) -> Result<Vec<parameter_sistem::Model>, DbErr> {
        parameter_sistem::Entity::find()
            .filter(parameter_sistem::Column::Kunci.eq(kunci))
            .order_by_desc(parameter_sistem::Column::BerlakuMulai)
            .order_by_desc(parameter_sistem::Column::Id)
            .all(&self.db).await
    }

    /// Semua kunci yang dikenal (distinct), terurut.
    pub async fn list_kunci(&self) -> Result<Vec<String>, DbErr> {
        let rows = parameter_sistem::Entity::find()
            .order_by_asc(parameter_sistem::Column::Kunci)
            .all(&self.db).await?;
        let mut out: Vec<String> = Vec::new();
        for r in rows { if !out.contains(&r.kunci) { out.push(r.kunci); } }
        Ok(out)
    }

    /// Seluruh riwayat versi semua kunci (untuk GET /parameter/riwayat).
    pub async fn list_riwayat(&self) -> Result<Vec<parameter_sistem::Model>, DbErr> {
        parameter_sistem::Entity::find()
            .order_by_asc(parameter_sistem::Column::Kunci)
            .order_by_desc(parameter_sistem::Column::BerlakuMulai)
            .order_by_desc(parameter_sistem::Column::Id)
            .all(&self.db).await
    }

    /// Sisipkan BARIS VERSI BARU. Baris lama tidak pernah diubah.
    #[allow(clippy::too_many_arguments)]
    pub async fn insert_versi(&self, kunci: &str, nilai: &str, satuan: &str, kelompok: &str, label: &str, jenis: &str, nilai_regulasi: Option<&str>, sumber_regulasi: Option<&str>, min_sah: Option<f64>, maks_sah: Option<f64>, berlaku_mulai: &str, alasan: Option<&str>, diubah_oleh_id: Option<i32>, diubah_oleh_nama: Option<&str>, dibuat_pada: &str) -> Result<parameter_sistem::Model, DbErr> {
        parameter_sistem::ActiveModel {
            kunci: Set(kunci.to_string()), nilai: Set(nilai.to_string()),
            satuan: Set(satuan.to_string()), kelompok: Set(kelompok.to_string()),
            label: Set(label.to_string()), jenis: Set(jenis.to_string()),
            nilai_regulasi: Set(nilai_regulasi.map(|s| s.to_string())),
            sumber_regulasi: Set(sumber_regulasi.map(|s| s.to_string())),
            min_sah: Set(min_sah), maks_sah: Set(maks_sah),
            berlaku_mulai: Set(berlaku_mulai.to_string()),
            alasan: Set(alasan.map(|s| s.to_string())),
            aktif: Set(true),
            diubah_oleh_id: Set(diubah_oleh_id),
            diubah_oleh_nama: Set(diubah_oleh_nama.map(|s| s.to_string())),
            dibuat_pada: Set(dibuat_pada.to_string()),
            ..Default::default()
        }.insert(&self.db).await
    }

    pub async fn list_ptkp(&self) -> Result<Vec<ref_ptkp::Model>, DbErr> {
        ref_ptkp::Entity::find().order_by_asc(ref_ptkp::Column::StatusPtkp).all(&self.db).await
    }
    pub async fn find_ptkp(&self, status_ptkp: &str) -> Result<Option<ref_ptkp::Model>, DbErr> {
        ref_ptkp::Entity::find_by_id(status_ptkp.to_string()).one(&self.db).await
    }
    pub async fn list_pasal17(&self) -> Result<Vec<ref_tarif_pasal17::Model>, DbErr> {
        ref_tarif_pasal17::Entity::find().order_by_asc(ref_tarif_pasal17::Column::BatasBawah).all(&self.db).await
    }
    pub async fn list_ter(&self, kategori: &str) -> Result<Vec<ref_tarif_ter::Model>, DbErr> {
        ref_tarif_ter::Entity::find()
            .filter(ref_tarif_ter::Column::Kategori.eq(kategori))
            .order_by_asc(ref_tarif_ter::Column::BatasBawah).all(&self.db).await
    }
    pub async fn list_semua_ter(&self) -> Result<Vec<ref_tarif_ter::Model>, DbErr> {
        ref_tarif_ter::Entity::find()
            .order_by_asc(ref_tarif_ter::Column::Kategori)
            .order_by_asc(ref_tarif_ter::Column::BatasBawah).all(&self.db).await
    }
    pub async fn count_ter(&self) -> Result<u64, DbErr> { ref_tarif_ter::Entity::find().count(&self.db).await }
    pub async fn count_ptkp(&self) -> Result<u64, DbErr> { ref_ptkp::Entity::find().count(&self.db).await }
    pub async fn count_pasal17(&self) -> Result<u64, DbErr> { ref_tarif_pasal17::Entity::find().count(&self.db).await }

    pub async fn insert_ptkp(&self, status_ptkp: &str, nilai_tahunan: i64, kategori_ter: &str) -> Result<(), DbErr> {
        ref_ptkp::ActiveModel {
            status_ptkp: Set(status_ptkp.to_string()), nilai_tahunan: Set(nilai_tahunan),
            kategori_ter: Set(kategori_ter.to_string()),
        }.insert(&self.db).await?;
        Ok(())
    }
    pub async fn insert_pasal17(&self, batas_bawah: i64, batas_atas: Option<i64>, tarif_persen: f64) -> Result<(), DbErr> {
        ref_tarif_pasal17::ActiveModel {
            batas_bawah: Set(batas_bawah), batas_atas: Set(batas_atas), tarif_persen: Set(tarif_persen),
            ..Default::default()
        }.insert(&self.db).await?;
        Ok(())
    }
    pub async fn insert_ter(&self, kategori: &str, batas_bawah: i64, batas_atas: Option<i64>, tarif_persen: f64) -> Result<(), DbErr> {
        ref_tarif_ter::ActiveModel {
            kategori: Set(kategori.to_string()), batas_bawah: Set(batas_bawah),
            batas_atas: Set(batas_atas), tarif_persen: Set(tarif_persen),
            ..Default::default()
        }.insert(&self.db).await?;
        Ok(())
    }

    /// Penanda langkah migrasi data satu-kali (migrasi 012).
    pub async fn penanda_ada(&self, kunci: &str) -> Result<bool, DbErr> {
        use crate::entities::penanda_migrasi_data;
        Ok(penanda_migrasi_data::Entity::find_by_id(kunci.to_string()).one(&self.db).await?.is_some())
    }
    pub async fn penanda_tandai(&self, kunci: &str, pada: &str) -> Result<(), DbErr> {
        use crate::entities::penanda_migrasi_data;
        penanda_migrasi_data::ActiveModel {
            kunci: Set(kunci.to_string()), dijalankan_pada: Set(pada.to_string()),
        }.insert(&self.db).await?;
        Ok(())
    }
}
