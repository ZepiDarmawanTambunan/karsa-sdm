use crate::entities::karyawan;
use crate::models::KaryawanInput;
use sea_orm::*;

#[derive(Clone)]
pub struct KaryawanRepository { db: DatabaseConnection }
impl KaryawanRepository {
    pub fn new(db: DatabaseConnection) -> Self { Self { db } }
    pub async fn list(&self, search: Option<&str>, divisi: Option<&str>, status: Option<&str>) -> Result<Vec<karyawan::Model>, DbErr> {
        let mut q = karyawan::Entity::find();
        if let Some(s) = search { if !s.is_empty() { q = q.filter(karyawan::Column::Nama.like(format!("%{s}%"))); } }
        if let Some(d) = divisi { if !d.is_empty() { q = q.filter(karyawan::Column::Divisi.eq(d)); } }
        if let Some(s) = status { if !s.is_empty() { q = q.filter(karyawan::Column::Status.eq(s)); } }
        q.order_by_asc(karyawan::Column::Id).all(&self.db).await
    }
    pub async fn find_by_id(&self, id: i32) -> Result<Option<karyawan::Model>, DbErr> {
        karyawan::Entity::find_by_id(id).one(&self.db).await
    }
    /// Cari berdasarkan email persis (untuk cek keunikan → 409 CONFLICT).
    pub async fn find_by_email(&self, email: &str) -> Result<Option<karyawan::Model>, DbErr> {
        karyawan::Entity::find().filter(karyawan::Column::Email.eq(email)).one(&self.db).await
    }
    pub async fn list_aktif(&self) -> Result<Vec<karyawan::Model>, DbErr> {
        karyawan::Entity::find().filter(karyawan::Column::Status.eq("Aktif")).order_by_asc(karyawan::Column::Id).all(&self.db).await
    }
    pub async fn count_all(&self) -> Result<u64, DbErr> { karyawan::Entity::find().count(&self.db).await }
    pub async fn count_by_status(&self, status: &str) -> Result<u64, DbErr> {
        karyawan::Entity::find().filter(karyawan::Column::Status.eq(status)).count(&self.db).await
    }
    /// Total "karyawan aktif" untuk dashboard: semua karyawan KECUALI yang
    /// berstatus Nonaktif (karyawan Cuti tetap terhitung — ia masih karyawan
    /// aktif yang sedang mengambil cuti).
    pub async fn count_selain_nonaktif(&self) -> Result<u64, DbErr> {
        karyawan::Entity::find().filter(karyawan::Column::Status.ne("Nonaktif")).count(&self.db).await
    }
    /// Daftar divisi DINAMIS: nilai distinct dari kolom divisi tabel
    /// karyawan, terurut abjad. Divisi baru yang lahir dari data karyawan
    /// otomatis muncul di sini — tidak ada daftar divisi di kode.
    pub async fn list_divisi(&self) -> Result<Vec<String>, DbErr> {
        let rows = karyawan::Entity::find()
            .order_by_asc(karyawan::Column::Divisi).all(&self.db).await?;
        let mut out: Vec<String> = Vec::new();
        for r in rows { if !r.divisi.is_empty() && !out.contains(&r.divisi) { out.push(r.divisi); } }
        Ok(out)
    }
    pub async fn create(&self, i: &KaryawanInput) -> Result<karyawan::Model, DbErr> {
        karyawan::ActiveModel {
            nama: Set(i.nama.clone()), email: Set(i.email.clone()), telepon: Set(i.telepon.clone().unwrap_or_default()),
            divisi: Set(i.divisi.clone()), jabatan: Set(i.jabatan.clone()),
            status: Set(i.status.clone().unwrap_or_else(|| "Aktif".to_string())),
            tanggal_masuk: Set(i.tanggal_masuk.clone()), gaji_pokok: Set(i.gaji_pokok), ..Default::default()
        }.insert(&self.db).await
    }
    pub async fn update(&self, id: i32, i: &KaryawanInput) -> Result<Option<karyawan::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: karyawan::ActiveModel = m.into();
        a.nama = Set(i.nama.clone()); a.email = Set(i.email.clone());
        a.telepon = Set(i.telepon.clone().unwrap_or_default());
        a.divisi = Set(i.divisi.clone()); a.jabatan = Set(i.jabatan.clone());
        if let Some(s) = &i.status { a.status = Set(s.clone()); }
        a.tanggal_masuk = Set(i.tanggal_masuk.clone()); a.gaji_pokok = Set(i.gaji_pokok);
        Ok(Some(a.update(&self.db).await?))
    }
    /// Ubah status karyawan (Aktif/Cuti/Nonaktif). Inilah pengganti fitur
    /// hapus: karyawan yang berelasi TIDAK dihapus — dinonaktifkan —
    /// sehingga seluruh riwayatnya (absensi, cuti, payroll, kinerja,
    /// onboarding) tetap utuh dan bisa dilihat.
    pub async fn update_status(&self, id: i32, status: &str) -> Result<Option<karyawan::Model>, DbErr> {
        let Some(m) = self.find_by_id(id).await? else { return Ok(None) };
        let mut a: karyawan::ActiveModel = m.into();
        a.status = Set(status.to_string());
        Ok(Some(a.update(&self.db).await?))
    }
}
