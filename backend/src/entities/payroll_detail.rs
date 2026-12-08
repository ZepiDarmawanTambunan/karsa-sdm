use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// Rincian per baris slip gaji (migrasi 008): nama komponen disimpan
/// sebagai SNAPSHOT teks + jumlah final, sehingga slip lama tidak
/// berubah saat master komponen/parameter berubah.
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "payroll_detail")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub payroll_id: i32,
    pub nama_snapshot: String,
    /// PENGHASILAN, POTONGAN, BEBAN_PERUSAHAAN, atau INFO.
    pub jenis: String,
    pub jumlah: i64,
    pub urutan: i32,
    pub keterangan: Option<String>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
