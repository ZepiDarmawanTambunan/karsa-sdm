use crate::entities::user;
use sea_orm::*;

#[derive(Clone)]
pub struct UserRepository { db: DatabaseConnection }
impl UserRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }
    pub async fn count(&self) -> Result<u64, DbErr> { user::Entity::find().count(&self.db).await }
    pub async fn find_by_email(&self, email: &str) -> Result<Option<user::Model>, DbErr> {
        user::Entity::find().filter(user::Column::Email.eq(email)).one(&self.db).await
    }
    pub async fn find_by_id(&self, id: i32) -> Result<Option<user::Model>, DbErr> {
        user::Entity::find_by_id(id).one(&self.db).await
    }
    /// Akun yang tertaut ke karyawan tertentu (satu karyawan maksimal
    /// tertaut ke satu akun — dipakai cek konflik 409).
    pub async fn find_by_karyawan_id(&self, karyawan_id: i32) -> Result<Option<user::Model>, DbErr> {
        user::Entity::find().filter(user::Column::KaryawanId.eq(karyawan_id)).one(&self.db).await
    }
    pub async fn list_all(&self) -> Result<Vec<user::Model>, DbErr> {
        user::Entity::find().order_by_asc(user::Column::Id).all(&self.db).await
    }
    /// Jumlah Admin HR yang masih AKTIF — pengaman anti-lockout saat
    /// menonaktifkan/mengubah peran admin.
    pub async fn count_admin_aktif(&self) -> Result<u64, DbErr> {
        user::Entity::find()
            .filter(user::Column::Peran.eq("Admin HR"))
            .filter(user::Column::Aktif.eq(true))
            .count(&self.db).await
    }
    pub async fn create(&self, nama: &str, email: &str, password_hash: &str, peran: &str, karyawan_id: Option<i32>) -> Result<user::Model, DbErr> {
        user::ActiveModel {
            nama: Set(nama.to_string()), email: Set(email.to_string()),
            password_hash: Set(password_hash.to_string()), peran: Set(peran.to_string()),
            karyawan_id: Set(karyawan_id), aktif: Set(true), ..Default::default()
        }.insert(&self.db).await
    }
    /// Ubah profil akun: nama, email, peran, tautan karyawan
    /// (karyawan_id None = lepas tautan). PUT bersifat penggantian penuh
    /// untuk field-field ini.
    pub async fn update_profil(&self, id: i32, nama: &str, email: &str, peran: &str, karyawan_id: Option<i32>) -> Result<Option<user::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: user::ActiveModel = m.into();
        a.nama = Set(nama.to_string());
        a.email = Set(email.to_string());
        a.peran = Set(peran.to_string());
        a.karyawan_id = Set(karyawan_id);
        Ok(Some(a.update(&self.db).await?))
    }
    pub async fn update_password(&self, id: i32, password_hash: &str) -> Result<Option<user::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: user::ActiveModel = m.into();
        a.password_hash = Set(password_hash.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
    /// Aktif/nonaktifkan akun. Akun tidak pernah dihapus: riwayat dan
    /// tautannya tetap ada; token yang beredar langsung mati karena
    /// ekstraktor AuthUser mengecek kolom ini di setiap request.
    pub async fn update_aktif(&self, id: i32, aktif: bool) -> Result<Option<user::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: user::ActiveModel = m.into();
        a.aktif = Set(aktif);
        Ok(Some(a.update(&self.db).await?))
    }
}
