use crate::entities::jam_kerja;
use crate::models::JamKerjaInput;
use sea_orm::*;

#[derive(Clone)]
pub struct JamKerjaRepository { db: DatabaseConnection }
impl JamKerjaRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }
    pub async fn list(&self) -> Result<Vec<jam_kerja::Model>, DbErr> {
        jam_kerja::Entity::find().order_by_asc(jam_kerja::Column::Id).all(&self.db).await
    }
    pub async fn find_by_id(&self, id: i32) -> Result<Option<jam_kerja::Model>, DbErr> {
        jam_kerja::Entity::find_by_id(id).one(&self.db).await
    }
    pub async fn find_by_nama(&self, nama: &str) -> Result<Option<jam_kerja::Model>, DbErr> {
        jam_kerja::Entity::find().filter(jam_kerja::Column::Nama.eq(nama)).one(&self.db).await
    }
    pub async fn count(&self) -> Result<u64, DbErr> { jam_kerja::Entity::find().count(&self.db).await }
    /// Pola TETAP yang aktif (pola bawaan perusahaan). Bila ada lebih
    /// dari satu, yang pertama (id terkecil) yang dipakai.
    pub async fn find_tetap_aktif(&self) -> Result<Option<jam_kerja::Model>, DbErr> {
        jam_kerja::Entity::find()
            .filter(jam_kerja::Column::Tipe.eq("TETAP"))
            .filter(jam_kerja::Column::Aktif.eq(true))
            .order_by_asc(jam_kerja::Column::Id).one(&self.db).await
    }
    pub async fn create(&self, i: &JamKerjaInput) -> Result<jam_kerja::Model, DbErr> {
        jam_kerja::ActiveModel {
            nama: Set(i.nama.clone()), tipe: Set(i.tipe.clone()),
            jam_masuk: Set(i.jam_masuk.clone()), jam_keluar: Set(i.jam_keluar.clone()),
            lintas_hari: Set(i.lintas_hari.unwrap_or(false)),
            toleransi_menit: Set(i.toleransi_menit.unwrap_or(0)),
            hari_kerja: Set(i.hari_kerja.clone()),
            aktif: Set(true), ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn update(&self, id: i32, i: &JamKerjaInput) -> Result<Option<jam_kerja::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: jam_kerja::ActiveModel = m.into();
        a.nama = Set(i.nama.clone()); a.tipe = Set(i.tipe.clone());
        a.jam_masuk = Set(i.jam_masuk.clone()); a.jam_keluar = Set(i.jam_keluar.clone());
        a.lintas_hari = Set(i.lintas_hari.unwrap_or(false));
        a.toleransi_menit = Set(i.toleransi_menit.unwrap_or(0));
        a.hari_kerja = Set(i.hari_kerja.clone());
        Ok(Some(a.update(&self.db).await?))
    }
    /// Aktif/nonaktifkan pola. Pola yang sudah punya roster/riwayat
    /// TIDAK dihapus — dinonaktifkan (tidak bisa dipasang ke roster
    /// baru; roster lama yang sudah terpasang tetap dihormati).
    pub async fn update_aktif(&self, id: i32, aktif: bool) -> Result<Option<jam_kerja::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: jam_kerja::ActiveModel = m.into();
        a.aktif = Set(aktif);
        Ok(Some(a.update(&self.db).await?))
    }
}
