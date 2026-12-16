//! Keputusan deteksi gambar dari skor model on-device.
//!
//! Model berjalan di shim Android (runtime OS, misalnya TFLite); shim hanya
//! menyerahkan skor 0..1 per kategori. Inti memutuskan ambang, verdict, dan
//! provenance model. Tidak ada gambar yang disimpan di sini.
//!
//! Deteksi kata kunci teks sudah ada di `policy::matcher::find_keywords`.

use serde::{Deserialize, Serialize};

/// Panjang hash SHA-256 dalam heksadesimal.
pub const SHA256_HEX_LEN: usize = 64;
/// Batas panjang nama model.
pub const MAX_MODEL_NAME: usize = 128;
/// Batas panjang versi model.
pub const MAX_MODEL_VERSION: usize = 64;
/// Ambang bawaan untuk menandai.
pub const DEFAULT_FLAG: f32 = 0.8;
/// Ambang bawaan untuk meninjau.
pub const DEFAULT_REVIEW: f32 = 0.5;

/// Kategori gambar yang diskor model.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ImageCategory {
    Nsfw,
    Violence,
    SelfHarm,
}

impl ImageCategory {
    pub const ALL: [Self; 3] = [Self::Nsfw, Self::Violence, Self::SelfHarm];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Nsfw => "nsfw",
            Self::Violence => "violence",
            Self::SelfHarm => "self_harm",
        }
    }
}

/// Skor model per kategori, masing-masing 0..1.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct ImageScores {
    pub nsfw: f32,
    pub violence: f32,
    pub self_harm: f32,
}

/// Hasil keputusan untuk satu kategori.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ImageVerdict {
    Clear,
    Review,
    Flag,
}

/// Satu temuan: kategori, skor asal, dan verdict.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct ImageFinding {
    pub category: ImageCategory,
    pub score: f32,
    pub verdict: ImageVerdict,
}

/// Ambang keputusan. `flag` harus lebih besar dari `review`.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, uniffi::Record)]
pub struct DetectThresholds {
    pub review: f32,
    pub flag: f32,
}

impl Default for DetectThresholds {
    fn default() -> Self {
        Self {
            review: DEFAULT_REVIEW,
            flag: DEFAULT_FLAG,
        }
    }
}

/// Provenance model yang dipakai shim, supaya laporan bisa menyebut asalnya.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ModelInfo {
    pub name: String,
    pub version: String,
    pub sha256: String,
}

/// Kesalahan kontrak deteksi.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DetectError {
    #[error("skor tidak valid")]
    InvalidScore,
    #[error("ambang tidak valid")]
    InvalidThreshold,
    #[error("info model tidak valid")]
    InvalidModel,
}

fn valid_score(score: f32) -> bool {
    score.is_finite() && (0.0..=1.0).contains(&score)
}

fn valid_thresholds(t: &DetectThresholds) -> bool {
    valid_score(t.review) && valid_score(t.flag) && t.review < t.flag
}

impl ImageScores {
    /// Skor untuk satu kategori.
    pub fn for_category(&self, category: ImageCategory) -> f32 {
        match category {
            ImageCategory::Nsfw => self.nsfw,
            ImageCategory::Violence => self.violence,
            ImageCategory::SelfHarm => self.self_harm,
        }
    }

    /// Semua skor harus berhingga dan berada di 0..=1.
    pub fn validate(&self) -> Result<(), DetectError> {
        if ImageCategory::ALL
            .into_iter()
            .all(|c| valid_score(self.for_category(c)))
        {
            Ok(())
        } else {
            Err(DetectError::InvalidScore)
        }
    }
}

impl DetectThresholds {
    pub fn validate(&self) -> Result<(), DetectError> {
        if valid_thresholds(self) {
            Ok(())
        } else {
            Err(DetectError::InvalidThreshold)
        }
    }
}

impl ModelInfo {
    /// Nama dan versi tidak kosong; hash persis 64 heksadesimal huruf kecil.
    pub fn validate(&self) -> Result<(), DetectError> {
        let name_ok = !self.name.is_empty()
            && self.name.len() <= MAX_MODEL_NAME
            && !self.name.chars().any(|c| c.is_control());
        let version_ok = !self.version.is_empty()
            && self.version.len() <= MAX_MODEL_VERSION
            && !self.version.chars().any(|c| c.is_control());
        let hash_ok = self.sha256.len() == SHA256_HEX_LEN
            && self
                .sha256
                .chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase());
        if name_ok && version_ok && hash_ok {
            Ok(())
        } else {
            Err(DetectError::InvalidModel)
        }
    }
}

/// Verdict satu skor terhadap ambang.
pub fn verdict_for(score: f32, thresholds: &DetectThresholds) -> Result<ImageVerdict, DetectError> {
    if !valid_score(score) {
        return Err(DetectError::InvalidScore);
    }
    thresholds.validate()?;
    Ok(if score >= thresholds.flag {
        ImageVerdict::Flag
    } else if score >= thresholds.review {
        ImageVerdict::Review
    } else {
        ImageVerdict::Clear
    })
}

/// Temuan untuk semua kategori, urut tetap. Pemanggil menyaring yang bukan
/// `Clear` untuk memicu peringatan.
pub fn classify_images(
    scores: &ImageScores,
    thresholds: &DetectThresholds,
) -> Result<Vec<ImageFinding>, DetectError> {
    scores.validate()?;
    thresholds.validate()?;
    ImageCategory::ALL
        .into_iter()
        .map(|category| {
            let score = scores.for_category(category);
            Ok(ImageFinding {
                category,
                score,
                verdict: verdict_for(score, thresholds)?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clear() -> ImageScores {
        ImageScores {
            nsfw: 0.1,
            violence: 0.1,
            self_harm: 0.1,
        }
    }

    #[test]
    fn ambang_bawaan_membagi_clear_review_flag() {
        let t = DetectThresholds::default();
        assert_eq!(verdict_for(0.49, &t), Ok(ImageVerdict::Clear));
        assert_eq!(verdict_for(0.5, &t), Ok(ImageVerdict::Review));
        assert_eq!(verdict_for(0.79, &t), Ok(ImageVerdict::Review));
        assert_eq!(verdict_for(0.8, &t), Ok(ImageVerdict::Flag));
        assert_eq!(verdict_for(1.0, &t), Ok(ImageVerdict::Flag));
    }

    #[test]
    fn skor_aneh_ditolak() {
        for bad in [f32::NAN, f32::INFINITY, -0.1, 1.1] {
            let scores = ImageScores {
                nsfw: bad,
                ..clear()
            };
            assert_eq!(scores.validate(), Err(DetectError::InvalidScore), "{bad}");
            assert_eq!(
                verdict_for(bad, &DetectThresholds::default()),
                Err(DetectError::InvalidScore)
            );
        }
    }

    #[test]
    fn ambang_tidak_logis_ditolak() {
        for (review, flag) in [
            (0.8, 0.8),
            (0.9, 0.5),
            (-0.1, 0.5),
            (0.5, 1.1),
            (f32::NAN, 0.5),
        ] {
            let t = DetectThresholds { review, flag };
            assert_eq!(
                t.validate(),
                Err(DetectError::InvalidThreshold),
                "{review}/{flag}"
            );
        }
    }

    #[test]
    fn klasifikasi_mengembalikan_semua_kategori_berurutan() {
        let scores = ImageScores {
            nsfw: 0.9,
            violence: 0.6,
            self_harm: 0.1,
        };
        let findings = classify_images(&scores, &DetectThresholds::default()).unwrap();
        assert_eq!(findings.len(), 3);
        assert_eq!(findings[0].category, ImageCategory::Nsfw);
        assert_eq!(findings[0].verdict, ImageVerdict::Flag);
        assert_eq!(findings[1].verdict, ImageVerdict::Review);
        assert_eq!(findings[2].verdict, ImageVerdict::Clear);
        let alerts: Vec<_> = findings
            .iter()
            .filter(|f| f.verdict != ImageVerdict::Clear)
            .collect();
        assert_eq!(alerts.len(), 2);
    }

    #[test]
    fn info_model_butuh_hash_lengkap() {
        let mut info = ModelInfo {
            name: "nsfw-mobilenet".into(),
            version: "1".into(),
            sha256: "a".repeat(SHA256_HEX_LEN),
        };
        assert_eq!(info.validate(), Ok(()));
        info.sha256 = "A".repeat(SHA256_HEX_LEN);
        assert_eq!(info.validate(), Err(DetectError::InvalidModel));
        info.sha256 = "a".repeat(SHA256_HEX_LEN - 1);
        assert_eq!(info.validate(), Err(DetectError::InvalidModel));
        info.sha256 = "a".repeat(SHA256_HEX_LEN);
        info.name = "  ".into();
        assert_eq!(info.validate(), Ok(())); // spasi adalah nama, bukan kontrol
        info.name = String::new();
        assert_eq!(info.validate(), Err(DetectError::InvalidModel));
        info.name = "x\n".into();
        assert_eq!(info.validate(), Err(DetectError::InvalidModel));
    }
}
