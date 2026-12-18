//! Katalog aplikasi bawaan dan kustom.
//!
//! Katalog memetakan domain ke aplikasi dan kategori. Dashboard memakai
//! katalog untuk memperluas pilihan blokir menjadi daftar domain. Agen Android
//! tetap hanya menerima `blocked_domains`.

use super::domain::normalize_domain;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::fmt;

pub const MAX_CATALOG_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_APPS: usize = 500;
pub const MAX_DOMAINS_PER_APP: usize = 200;
pub const MAX_ID_LEN: usize = 64;
pub const MAX_NAME_LEN: usize = 64;

/// Kategori aplikasi yang ditampilkan di dashboard.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum AppCategory {
    Social,
    Video,
    Games,
    Messaging,
    Education,
    Other,
}

impl AppCategory {
    pub const ALL: [AppCategory; 6] = [
        AppCategory::Social,
        AppCategory::Video,
        AppCategory::Games,
        AppCategory::Messaging,
        AppCategory::Education,
        AppCategory::Other,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            AppCategory::Social => "social",
            AppCategory::Video => "video",
            AppCategory::Games => "games",
            AppCategory::Messaging => "messaging",
            AppCategory::Education => "education",
            AppCategory::Other => "other",
        }
    }
}

impl fmt::Display for AppCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Satu aplikasi dalam katalog.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AppCatalogEntry {
    pub id: String,
    pub name: String,
    pub category: AppCategory,
    pub domains: Vec<String>,
}

/// Pilihan blokir orang tua yang disimpan dashboard.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(default)]
pub struct AppSelection {
    pub blocked_apps: Vec<String>,
    pub blocked_categories: Vec<AppCategory>,
}

/// Hasil pencocokan domain ke aplikasi.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct DomainMatch {
    pub host: String,
    pub app_id: Option<String>,
    pub category: Option<AppCategory>,
    pub matched_domain: Option<String>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CatalogError {
    #[error("JSON katalog rusak")]
    InvalidJson,
    #[error("berkas katalog melebihi 2 MiB")]
    TooLarge,
    #[error("versi katalog tidak valid")]
    InvalidVersion,
    #[error("ID aplikasi tidak valid")]
    InvalidId,
    #[error("ID aplikasi duplikat")]
    DuplicateId,
    #[error("nama aplikasi tidak valid")]
    InvalidName,
    #[error("domain aplikasi tidak valid")]
    InvalidDomain,
    #[error("terlalu banyak aplikasi")]
    TooManyApps,
    #[error("terlalu banyak domain untuk satu aplikasi")]
    TooManyDomains,
}

#[derive(Serialize, Deserialize)]
struct CatalogFile {
    version: u32,
    entries: Vec<AppCatalogEntry>,
}

/// Katalog tervalidasi dengan indeks domain untuk pencarian sufiks.
#[derive(Clone, Debug)]
pub struct AppCatalog {
    version: u32,
    entries: Vec<AppCatalogEntry>,
    index: HashMap<String, (String, AppCategory)>,
}

impl Default for AppCatalog {
    fn default() -> Self {
        Self::empty()
    }
}

impl AppCatalog {
    pub fn empty() -> Self {
        Self {
            version: 1,
            entries: Vec::new(),
            index: HashMap::new(),
        }
    }

    /// Katalog bawaan. Katalog kosong bila aset bawaan tidak valid.
    pub fn bundled() -> Self {
        Self::parse(include_str!("catalog/default.json")).unwrap_or_else(|_| Self::empty())
    }

    pub fn parse(json: &str) -> Result<Self, CatalogError> {
        if json.len() > MAX_CATALOG_BYTES {
            return Err(CatalogError::TooLarge);
        }
        let json = json.trim_start_matches('\u{feff}');
        let file: CatalogFile =
            serde_json::from_str(json).map_err(|_| CatalogError::InvalidJson)?;
        Self::from_entries(file.version, file.entries)
    }

    pub fn from_entries(version: u32, entries: Vec<AppCatalogEntry>) -> Result<Self, CatalogError> {
        if version == 0 {
            return Err(CatalogError::InvalidVersion);
        }
        if entries.len() > MAX_APPS {
            return Err(CatalogError::TooManyApps);
        }
        let mut seen_ids = BTreeSet::new();
        let mut index: HashMap<String, (String, AppCategory)> = HashMap::new();
        let mut cleaned = Vec::with_capacity(entries.len());
        for mut entry in entries {
            entry.id = entry.id.trim().to_ascii_lowercase();
            if entry.id.is_empty()
                || entry.id.len() > MAX_ID_LEN
                || !entry
                    .id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            {
                return Err(CatalogError::InvalidId);
            }
            if !seen_ids.insert(entry.id.clone()) {
                return Err(CatalogError::DuplicateId);
            }
            entry.name = entry.name.trim().to_string();
            if entry.name.is_empty() || entry.name.chars().count() > MAX_NAME_LEN {
                return Err(CatalogError::InvalidName);
            }
            if entry.domains.is_empty() || entry.domains.len() > MAX_DOMAINS_PER_APP {
                return Err(if entry.domains.is_empty() {
                    CatalogError::InvalidDomain
                } else {
                    CatalogError::TooManyDomains
                });
            }
            let mut domains = BTreeSet::new();
            for raw in &entry.domains {
                let domain = normalize_domain(raw).ok_or(CatalogError::InvalidDomain)?;
                domains.insert(domain);
            }
            entry.domains = domains.into_iter().collect();
            for domain in &entry.domains {
                match index.get(domain) {
                    Some((existing_id, _)) if existing_id < &entry.id => {}
                    _ => {
                        index.insert(domain.clone(), (entry.id.clone(), entry.category));
                    }
                }
            }
            cleaned.push(entry);
        }
        Ok(Self {
            version,
            entries: cleaned,
            index,
        })
    }

    pub fn version(&self) -> u32 {
        self.version
    }

    pub fn entries(&self) -> &[AppCatalogEntry] {
        &self.entries
    }

    /// Cari aplikasi untuk satu host. Domain terpanjang menang.
    pub fn lookup(&self, host: &str) -> Option<DomainMatch> {
        let host = normalize_domain(host)?;
        let mut start = 0;
        loop {
            let candidate = &host[start..];
            if let Some((app_id, category)) = self.index.get(candidate) {
                let matched_domain = candidate.to_string();
                return Some(DomainMatch {
                    host,
                    app_id: Some(app_id.clone()),
                    category: Some(*category),
                    matched_domain: Some(matched_domain),
                });
            }
            let pos = host[start..].find('.')?;
            start += pos + 1;
        }
    }

    /// Gabungkan aplikasi dan kategori terpilih menjadi domain unik terurut.
    pub fn expand(&self, selection: &AppSelection) -> Vec<String> {
        let mut domains: Vec<String> = self.expand_categories(selection).into_keys().collect();
        domains.sort();
        domains
    }

    /// Seperti `expand`, tetapi setiap domain membawa label kategori aplikasinya.
    pub fn expand_categories(&self, selection: &AppSelection) -> HashMap<String, String> {
        let apps: BTreeSet<&str> = selection.blocked_apps.iter().map(String::as_str).collect();
        let categories: BTreeSet<AppCategory> =
            selection.blocked_categories.iter().copied().collect();
        let mut domains = HashMap::new();
        for entry in &self.entries {
            if apps.contains(entry.id.as_str()) || categories.contains(&entry.category) {
                for domain in &entry.domains {
                    domains
                        .entry(domain.clone())
                        .or_insert_with(|| entry.category.as_str().to_string());
                }
            }
        }
        domains
    }

    /// ID pilihan yang tidak ada di katalog.
    pub fn unknown_app_ids(&self, selection: &AppSelection) -> Vec<String> {
        let known: BTreeSet<&str> = self.entries.iter().map(|entry| entry.id.as_str()).collect();
        let unknown: BTreeSet<String> = selection
            .blocked_apps
            .iter()
            .filter(|id| !known.contains(id.as_str()))
            .cloned()
            .collect();
        unknown.into_iter().collect()
    }

    pub fn to_json(&self) -> String {
        let value = serde_json::json!({
            "version": self.version,
            "entries": &self.entries,
        });
        serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, category: AppCategory, domains: &[&str]) -> AppCatalogEntry {
        AppCatalogEntry {
            id: id.into(),
            name: id.into(),
            category,
            domains: domains.iter().map(|d| d.to_string()).collect(),
        }
    }

    #[test]
    fn bundled_catalog_is_valid_and_large_enough() {
        let catalog = AppCatalog::bundled();
        assert!(catalog.entries().len() >= 20);
        assert!(catalog.lookup("www.tiktok.com").is_some());
    }

    #[test]
    fn parse_rejects_bad_id_and_duplicate() {
        let mut bad = entry("Tik Tok!", AppCategory::Social, &["example.com"]);
        bad.id = "Tik Tok!".into();
        assert_eq!(
            AppCatalog::from_entries(1, vec![bad]).unwrap_err(),
            CatalogError::InvalidId
        );
        let dup = vec![
            entry("same", AppCategory::Social, &["a.com"]),
            entry("same", AppCategory::Games, &["b.com"]),
        ];
        assert_eq!(
            AppCatalog::from_entries(1, dup).unwrap_err(),
            CatalogError::DuplicateId
        );
    }

    #[test]
    fn parse_rejects_invalid_domain() {
        let bad = entry("app", AppCategory::Other, &["not a domain"]);
        assert_eq!(
            AppCatalog::from_entries(1, vec![bad]).unwrap_err(),
            CatalogError::InvalidDomain
        );
    }

    #[test]
    fn lookup_prefers_longest_domain_and_matches_subdomains() {
        let catalog = AppCatalog::from_entries(
            1,
            vec![
                entry("parent", AppCategory::Social, &["example.com"]),
                entry("child", AppCategory::Games, &["game.example.com"]),
            ],
        )
        .unwrap();
        let hit = catalog.lookup("cdn.game.example.com").unwrap();
        assert_eq!(hit.app_id.as_deref(), Some("child"));
        assert_eq!(hit.matched_domain.as_deref(), Some("game.example.com"));
        assert!(catalog.lookup("notexample.com").is_none());
    }

    #[test]
    fn shared_domain_resolves_by_smallest_id() {
        let catalog = AppCatalog::from_entries(
            1,
            vec![
                entry("zeta", AppCategory::Social, &["shared.example.com"]),
                entry("alpha", AppCategory::Games, &["shared.example.com"]),
            ],
        )
        .unwrap();
        let hit = catalog.lookup("shared.example.com").unwrap();
        assert_eq!(hit.app_id.as_deref(), Some("alpha"));
    }

    #[test]
    fn expand_unions_apps_and_categories_without_duplicates() {
        let catalog = AppCatalog::from_entries(
            1,
            vec![
                entry("chat", AppCategory::Messaging, &["chat.com", "shared.com"]),
                entry("game", AppCategory::Games, &["game.com", "shared.com"]),
            ],
        )
        .unwrap();
        let selection = AppSelection {
            blocked_apps: vec!["chat".into(), "missing".into()],
            blocked_categories: vec![AppCategory::Games],
        };
        assert_eq!(
            catalog.expand(&selection),
            vec!["chat.com", "game.com", "shared.com"]
        );
        assert_eq!(catalog.unknown_app_ids(&selection), vec!["missing"]);
        let categories = catalog.expand_categories(&selection);
        assert_eq!(categories["chat.com"], "messaging");
        assert_eq!(categories["game.com"], "games");
        assert_eq!(categories["shared.com"], "messaging");
    }

    #[test]
    #[ignore]
    fn bench_lookup_10k() {
        use std::time::Instant;
        let entries: Vec<AppCatalogEntry> = (0..200)
            .map(|i| AppCatalogEntry {
                id: format!("app{i}"),
                name: format!("App {i}"),
                category: AppCategory::Other,
                domains: (0..20)
                    .map(|j| format!("d{j}.app{i}.example.com"))
                    .collect(),
            })
            .collect();
        let catalog = AppCatalog::from_entries(1, entries).unwrap();
        let hosts: Vec<String> = (0..10_000)
            .map(|i| format!("x.d{}.app{}.example.com", i % 20, i % 200))
            .collect();
        let start = Instant::now();
        let hits = hosts
            .iter()
            .filter(|host| catalog.lookup(host).is_some())
            .count();
        eprintln!("10k lookup: {:?}, hits {hits}", start.elapsed());
    }

    #[test]
    fn oversized_json_is_rejected() {
        let json = format!(
            "{{\"version\":1,\"entries\":[]}}{}",
            " ".repeat(MAX_CATALOG_BYTES)
        );
        assert_eq!(
            AppCatalog::parse(&json).unwrap_err(),
            CatalogError::TooLarge
        );
    }
}
