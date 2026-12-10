use crate::entities::{payroll, payroll_detail};
use sea_orm::*;

/// Parameter pembuatan baris payroll RESMI (migrasi 008): semua angka
/// adalah hasil hitung Service yang disimpan sebagai salinan final.
pub struct PayrollBaru {
    pub karyawan_id: i32,
    pub periode: String,
    pub gaji_pokok: i64,
    pub tunjangan: i64,
    pub bpjs_kesehatan: i64,
    pub bpjs_ketenagakerjaan: i64,
    pub pph21: i64,
    pub gaji_bersih: i64,
    pub bruto_pajak: i64,
    pub total_beban_perusahaan: i64,
    pub status_ptkp_snapshot: String,
    pub kategori_ter_snapshot: Option<String>,
    pub tarif_ter_snapshot: Option<f64>,
    pub bulan_terakhir: bool,
    pub versi_parameter_snapshot: String,
    pub nama_snapshot: String,
    pub divisi_snapshot: String,
    pub jabatan_snapshot: String,
}

#[derive(Clone)]
pub struct PayrollRepository { db: DatabaseConnection }
impl PayrollRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }
    pub async fn list(&self, periode: Option<&str>) -> Result<Vec<payroll::Model>, DbErr> {
        let mut q = payroll::Entity::find();
        if let Some(p) = periode { if !p.is_empty() { q = q.filter(payroll::Column::Periode.eq(p)); } }
        q.order_by_asc(payroll::Column::Id).all(&self.db).await
    }
    pub async fn find_by_id(&self, id: i32) -> Result<Option<payroll::Model>, DbErr> {
        payroll::Entity::find_by_id(id).one(&self.db).await
    }
    pub async fn exists(&self, karyawan_id: i32, periode: &str) -> Result<bool, DbErr> {
        Ok(payroll::Entity::find()
            .filter(payroll::Column::KaryawanId.eq(karyawan_id))
            .filter(payroll::Column::Periode.eq(periode)).count(&self.db).await? > 0)
    }
    pub async fn find_by_karyawan_periode(&self, karyawan_id: i32, periode: &str) -> Result<Option<payroll::Model>, DbErr> {
        payroll::Entity::find()
            .filter(payroll::Column::KaryawanId.eq(karyawan_id))
            .filter(payroll::Column::Periode.eq(periode)).one(&self.db).await
    }
    /// Hitung ulang baris payroll yang masih "Proses": nilai salinan
    /// diganti hasil hitung baru dan rincian snapshot diganti seluruhnya
    /// (id baris dipertahankan agar tautan slip stabil). Dipakai
    /// generate ulang; baris "Terbayar" tidak pernah lewat sini.
    pub async fn update_resmi(&self, id: i32, p: &PayrollBaru, detail: &[(String, String, i64, Option<String>)]) -> Result<Option<payroll::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: payroll::ActiveModel = m.into();
        a.gaji_pokok = Set(p.gaji_pokok);
        a.tunjangan = Set(p.tunjangan);
        a.bpjs_kesehatan = Set(p.bpjs_kesehatan);
        a.bpjs_ketenagakerjaan = Set(p.bpjs_ketenagakerjaan);
        a.pph21 = Set(p.pph21);
        a.gaji_bersih = Set(p.gaji_bersih);
        a.nama_snapshot = Set(Some(p.nama_snapshot.clone()));
        a.divisi_snapshot = Set(Some(p.divisi_snapshot.clone()));
        a.jabatan_snapshot = Set(Some(p.jabatan_snapshot.clone()));
        a.bruto_pajak = Set(p.bruto_pajak);
        a.total_beban_perusahaan = Set(p.total_beban_perusahaan);
        a.status_ptkp_snapshot = Set(Some(p.status_ptkp_snapshot.clone()));
        a.kategori_ter_snapshot = Set(p.kategori_ter_snapshot.clone());
        a.tarif_ter_snapshot = Set(p.tarif_ter_snapshot);
        a.bulan_terakhir = Set(p.bulan_terakhir);
        a.versi_parameter_snapshot = Set(Some(p.versi_parameter_snapshot.clone()));
        let m = a.update(&self.db).await?;
        payroll_detail::Entity::delete_many()
            .filter(payroll_detail::Column::PayrollId.eq(id)).exec(&self.db).await?;
        for (i, (nama, jenis, jumlah, keterangan)) in detail.iter().enumerate() {
            payroll_detail::ActiveModel {
                payroll_id: Set(id), nama_snapshot: Set(nama.clone()),
                jenis: Set(jenis.clone()), jumlah: Set(*jumlah),
                urutan: Set(i as i32 + 1), keterangan: Set(keterangan.clone()),
                ..Default::default()
            }.insert(&self.db).await?;
        }
        Ok(Some(m))
    }
    /// Buat baris payroll: seluruh komponen angka adalah NILAI SALINAN
    /// hasil hitung saat generate (tidak pernah dihitung ulang dari gaji
    /// master saat dibaca), dan nama/divisi/jabatan disimpan sebagai
    /// snapshot teks (migrasi 002).
    #[allow(clippy::too_many_arguments)]
    pub async fn create(&self, karyawan_id: i32, periode: &str, gaji_pokok: i64, tunjangan: i64, bpjs_kes: i64, bpjs_tk: i64, pph21: i64, gaji_bersih: i64, nama_snapshot: &str, divisi_snapshot: &str, jabatan_snapshot: &str) -> Result<payroll::Model, DbErr> {
        payroll::ActiveModel {
            karyawan_id: Set(karyawan_id), periode: Set(periode.to_string()), gaji_pokok: Set(gaji_pokok),
            tunjangan: Set(tunjangan), bpjs_kesehatan: Set(bpjs_kes), bpjs_ketenagakerjaan: Set(bpjs_tk),
            pph21: Set(pph21), gaji_bersih: Set(gaji_bersih), status: Set("Proses".to_string()),
            nama_snapshot: Set(Some(nama_snapshot.to_string())), divisi_snapshot: Set(Some(divisi_snapshot.to_string())),
            jabatan_snapshot: Set(Some(jabatan_snapshot.to_string())), ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn update_status(&self, id: i32, status: &str) -> Result<Option<payroll::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: payroll::ActiveModel = m.into();
        a.status = Set(status.to_string());
        Ok(Some(a.update(&self.db).await?))
    }

    /// Buat baris payroll resmi + rincian barisnya dalam satu
    /// rangkaian penyimpanan (detail adalah snapshot slip).
    pub async fn create_resmi(&self, p: &PayrollBaru, detail: &[(String, String, i64, Option<String>)]) -> Result<payroll::Model, DbErr> {
        let m = payroll::ActiveModel {
            karyawan_id: Set(p.karyawan_id), periode: Set(p.periode.clone()),
            gaji_pokok: Set(p.gaji_pokok), tunjangan: Set(p.tunjangan),
            bpjs_kesehatan: Set(p.bpjs_kesehatan), bpjs_ketenagakerjaan: Set(p.bpjs_ketenagakerjaan),
            pph21: Set(p.pph21), gaji_bersih: Set(p.gaji_bersih), status: Set("Proses".to_string()),
            nama_snapshot: Set(Some(p.nama_snapshot.clone())),
            divisi_snapshot: Set(Some(p.divisi_snapshot.clone())),
            jabatan_snapshot: Set(Some(p.jabatan_snapshot.clone())),
            bruto_pajak: Set(p.bruto_pajak), total_beban_perusahaan: Set(p.total_beban_perusahaan),
            status_ptkp_snapshot: Set(Some(p.status_ptkp_snapshot.clone())),
            kategori_ter_snapshot: Set(p.kategori_ter_snapshot.clone()),
            tarif_ter_snapshot: Set(p.tarif_ter_snapshot),
            bulan_terakhir: Set(p.bulan_terakhir),
            versi_parameter_snapshot: Set(Some(p.versi_parameter_snapshot.clone())),
            ..Default::default()
        }.insert(&self.db).await?;
        for (i, (nama, jenis, jumlah, keterangan)) in detail.iter().enumerate() {
            payroll_detail::ActiveModel {
                payroll_id: Set(m.id), nama_snapshot: Set(nama.clone()),
                jenis: Set(jenis.clone()), jumlah: Set(*jumlah),
                urutan: Set(i as i32 + 1), keterangan: Set(keterangan.clone()),
                ..Default::default()
            }.insert(&self.db).await?;
        }
        Ok(m)
    }
    pub async fn list_detail(&self, payroll_id: i32) -> Result<Vec<payroll_detail::Model>, DbErr> {
        payroll_detail::Entity::find()
            .filter(payroll_detail::Column::PayrollId.eq(payroll_id))
            .order_by_asc(payroll_detail::Column::Urutan).all(&self.db).await
    }
    /// Semua baris payroll satu karyawan dalam satu tahun kalender
    /// (periode "YYYY-...") — bahan rekonsiliasi Desember.
    pub async fn list_karyawan_tahun(&self, karyawan_id: i32, tahun: &str) -> Result<Vec<payroll::Model>, DbErr> {
        payroll::Entity::find()
            .filter(payroll::Column::KaryawanId.eq(karyawan_id))
            .filter(payroll::Column::Periode.like(format!("{tahun}%")))
            .order_by_asc(payroll::Column::Periode).all(&self.db).await
    }
}
