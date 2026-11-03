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
    pub async fn create(&self, nama: &str, email: &str, password_hash: &str, peran: &str, karyawan_id: Option<i32>) -> Result<user::Model, DbErr> {
        user::ActiveModel {
            nama: Set(nama.to_string()), email: Set(email.to_string()),
            password_hash: Set(password_hash.to_string()), peran: Set(peran.to_string()),
            karyawan_id: Set(karyawan_id), ..Default::default()
        }.insert(&self.db).await
    }
}
