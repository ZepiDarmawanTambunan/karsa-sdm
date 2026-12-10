use crate::entities::{jadwal_thr, thr_penerima};
use sea_orm::*;

/// Repository jadwal THR + penerima snapshot (migrasi 019).
#[derive(Clone)]
pub struct ThrRepository { db: DatabaseConnection }
impl ThrRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }

    pub async fn list_jadwal(&self) -> Result<Vec<jadwal_thr::Model>, DbErr> {
        jadwal_thr::Entity::find()
            .order_by_desc(jadwal_thr::Column::Tahun)
            .order_by_desc(jadwal_thr::Column::Id).all(&self.db).await
    }
    pub async fn find_jadwal(&self, id: i32) -> Result<Option<jadwal_thr::Model>, DbErr> {
        jadwal_thr::Entity::find_by_id(id).one(&self.db).await
    }
    pub async fn find_jadwal_tahun(&self, tahun: i32) -> Result<Option<jadwal_thr::Model>, DbErr> {
        jadwal_thr::Entity::find().filter(jadwal_thr::Column::Tahun.eq(tahun)).one(&self.db).await
    }
    pub async fn create_jadwal(&self, tahun: i32, tanggal_bayar: &str, keterangan: Option<&str>, sekarang: &str) -> Result<jadwal_thr::Model, DbErr> {
        jadwal_thr::ActiveModel {
            tahun: Set(tahun), tanggal_bayar: Set(tanggal_bayar.to_string()),
            keterangan: Set(keterangan.map(|s| s.to_string())), status: Set("RENCANA".to_string()),
            dibuat_pada: Set(sekarang.to_string()), diubah_pada: Set(sekarang.to_string()),
            dibayar_pada: Set(None),
            ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn set_status(&self, id: i32, status: &str, sekarang: &str) -> Result<Option<jadwal_thr::Model>, DbErr> {
        let Some(m) = self.find_jadwal(id).await? else { return Ok(None) };
        let mut a: jadwal_thr::ActiveModel = m.into();
        a.status = Set(status.to_string());
        if status == "TERBAYAR" { a.dibayar_pada = Set(Some(sekarang.to_string())); }
        a.diubah_pada = Set(sekarang.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
    pub async fn update_jadwal(&self, id: i32, tanggal_bayar: &str, keterangan: Option<&str>, sekarang: &str) -> Result<Option<jadwal_thr::Model>, DbErr> {
        let Some(m) = self.find_jadwal(id).await? else { return Ok(None) };
        let mut a: jadwal_thr::ActiveModel = m.into();
        a.tanggal_bayar = Set(tanggal_bayar.to_string());
        a.keterangan = Set(keterangan.map(|s| s.to_string()));
        a.diubah_pada = Set(sekarang.to_string());
        Ok(Some(a.update(&self.db).await?))
    }

    // ---------- Penerima ----------
    pub async fn list_penerima(&self, jadwal_id: i32) -> Result<Vec<thr_penerima::Model>, DbErr> {
        thr_penerima::Entity::find()
            .filter(thr_penerima::Column::JadwalId.eq(jadwal_id))
            .order_by_asc(thr_penerima::Column::KaryawanNama).all(&self.db).await
    }
    /// Ganti seluruh daftar penerima (dipakai saat buat & hitung
    /// ulang jadwal RENCANA): hapus baris jadwal ini lalu sisipkan
    /// snapshot baru. Baris penerima BUKAN riwayat — ia snapshot
    /// kerja jadwal; jadwal TERBAYAR tidak pernah dihitung ulang.
    pub async fn ganti_penerima(&self, jadwal_id: i32, baris: &[(i32, String, String, i32, i64, i64)]) -> Result<(), DbErr> {
        thr_penerima::Entity::delete_many()
            .filter(thr_penerima::Column::JadwalId.eq(jadwal_id)).exec(&self.db).await?;
        for (kid, nama, divisi, masa, upah, nominal) in baris {
            thr_penerima::ActiveModel {
                jadwal_id: Set(jadwal_id), karyawan_id: Set(*kid),
                karyawan_nama: Set(nama.clone()), divisi: Set(divisi.clone()),
                masa_kerja_bulan: Set(*masa), upah_sebulan: Set(*upah), nominal: Set(*nominal),
                payroll_id: Set(None),
                ..Default::default()
            }.insert(&self.db).await?;
        }
        Ok(())
    }
    /// Penerima THR TERBAYAR untuk satu karyawan pada periode
    /// (tanggal_bayar berada di bulan periode) yang belum masuk
    /// payroll — dipakai generate payroll.
    pub async fn penerima_untuk_periode(&self, karyawan_id: i32, periode: &str) -> Result<Vec<(jadwal_thr::Model, thr_penerima::Model)>, DbErr> {
        let jadwal = jadwal_thr::Entity::find()
            .filter(jadwal_thr::Column::Status.eq("TERBAYAR"))
            .filter(jadwal_thr::Column::TanggalBayar.like(format!("{periode}%")))
            .all(&self.db).await?;
        let mut out = Vec::new();
        for j in jadwal {
            if let Some(p) = thr_penerima::Entity::find()
                .filter(thr_penerima::Column::JadwalId.eq(j.id))
                .filter(thr_penerima::Column::KaryawanId.eq(karyawan_id))
                .filter(thr_penerima::Column::PayrollId.is_null())
                .one(&self.db).await?
            {
                out.push((j, p));
            }
        }
        Ok(out)
    }
    /// Lepaskan semua penerima THR dari satu baris payroll (dipakai
    /// saat baris itu dihitung ulang oleh generate).
    pub async fn lepaskan_payroll(&self, payroll_id: i32) -> Result<(), DbErr> {
        let rows = thr_penerima::Entity::find()
            .filter(thr_penerima::Column::PayrollId.eq(payroll_id)).all(&self.db).await?;
        for m in rows {
            let mut a: thr_penerima::ActiveModel = m.into();
            a.payroll_id = Set(None);
            a.update(&self.db).await?;
        }
        Ok(())
    }
    pub async fn tandai_payroll(&self, penerima_id: i32, payroll_id: i32) -> Result<(), DbErr> {
        if let Some(m) = thr_penerima::Entity::find_by_id(penerima_id).one(&self.db).await? {
            let mut a: thr_penerima::ActiveModel = m.into();
            a.payroll_id = Set(Some(payroll_id));
            a.update(&self.db).await?;
        }
        Ok(())
    }
}
