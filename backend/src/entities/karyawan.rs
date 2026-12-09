use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "karyawan")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub nama: String,
    pub email: String,
    pub telepon: String,
    pub divisi: String,
    pub jabatan: String,
    pub status: String,
    pub tanggal_masuk: String,
    pub gaji_pokok: i64,
    // Kolom payroll resmi (migrasi 008): status PTKP menentukan
    // kategori TER & nilai PTKP tahunan; kelas_risiko_jkk NULL berarti
    // mengikuti kelas JKK terpilih perusahaan (parameter).
    pub status_ptkp: String,
    pub npwp: Option<String>,
    pub kelas_risiko_jkk: Option<i32>,
    pub ikut_bpjs_kes: bool,
    pub ikut_bpjs_tk: bool,
    pub nama_bank: Option<String>,
    pub rekening_bank: Option<String>,
    // Atasan langsung (migrasi 012) untuk persetujuan berjenjang.
    pub atasan_id: Option<i32>,
    // Jenis kelamin 'L'/'P' (migrasi 013): menegakkan khusus_gender
    // master jenis cuti. NULL = belum diisi.
    pub jenis_kelamin: Option<String>,
    // Wilayah kerja (migrasi 013) untuk pencocokan upah minimum:
    // provinsi + kabupaten/kota opsional (UMK didahulukan).
    pub provinsi: Option<String>,
    pub kabupaten_kota: Option<String>,
    // Cabang tempat bekerja (migrasi 018) — master data ringan,
    // TANPA isolasi data antar cabang. NULL = belum ditentukan.
    pub cabang_id: Option<i32>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
