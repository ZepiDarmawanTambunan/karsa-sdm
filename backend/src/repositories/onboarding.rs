use crate::entities::onboarding;
use sea_orm::*;

#[derive(Clone)]
pub struct OnboardingRepository { db: DatabaseConnection }
impl OnboardingRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }
    pub async fn list(&self) -> Result<Vec<onboarding::Model>, DbErr> {
        onboarding::Entity::find().order_by_asc(onboarding::Column::Id).all(&self.db).await
    }
    pub async fn create(&self, nama: &str, tahap_persen: i32, tugas: &str) -> Result<onboarding::Model, DbErr> {
        onboarding::ActiveModel {
            nama: Set(nama.to_string()), tahap_persen: Set(tahap_persen), tugas: Set(tugas.to_string()),
            ..Default::default()
        }.insert(&self.db).await
    }
}
