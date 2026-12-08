use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Penugasan komponen gaji ke karyawan (migrasi 008) dengan nilai
/// override opsional per karyawan. Penugasan dinonaktifkan, bukan
/// dihapus, agar riwayat penugasan tetap ada.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "karyawan_komponen")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub karyawan_id: i32,
    pub komponen_id: i32,
    pub nilai_persen_override: Option<f64>,
    pub nilai_nominal_override: Option<i64>,
    pub aktif: bool,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
