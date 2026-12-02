//! Treatment guidance looked up by class id.
//!
//! `artifacts/diseases.db` is a committed SQLite database built from
//! `ml/disease_info.json` by `ml/build_diseases_db.py`. Keeping the lookup in
//! the interface rather than in the model backend means every backend gets the
//! same guidance for the same class id, and a backend never has to know about
//! pesticides or citations.

use std::path::Path;

use rusqlite::{Connection, OpenFlags, OptionalExtension};

/// One citation behind a piece of guidance.
#[derive(Debug, Clone, PartialEq)]
pub struct DiseaseSource {
    pub title: String,
    pub publisher: String,
    pub url: String,
}

/// Guidance for one class id.
#[derive(Debug, Clone, PartialEq)]
pub struct DiseaseInfo {
    pub name: String,
    pub crop: String,
    pub pathogen: Option<String>,
    pub healthy: bool,
    pub feedback: String,
    pub about: String,
    pub symptoms: Option<String>,
    pub spread: Option<String>,
    pub egypt: Option<String>,
    pub management: Vec<String>,
    pub treatment: Vec<String>,
    pub sources: Vec<DiseaseSource>,
}

/// Read-only handle to the guidance database.
pub struct GuidanceDb {
    connection: Connection,
}

impl GuidanceDb {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        Ok(Self { connection })
    }

    /// Guidance for a predicted class id, or `None` when the database has no
    /// row for it.
    pub fn for_class(&self, class_id: &str) -> rusqlite::Result<Option<DiseaseInfo>> {
        let row = self
            .connection
            .query_row(
                "SELECT name, crop, pathogen, healthy, feedback, about, symptoms, spread, egypt \
                 FROM diseases WHERE class_id = ?1",
                [class_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?,
                        row.get::<_, i64>(3)? != 0,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, Option<String>>(6)?,
                        row.get::<_, Option<String>>(7)?,
                        row.get::<_, Option<String>>(8)?,
                    ))
                },
            )
            .optional()?;
        let Some((name, crop, pathogen, healthy, feedback, about, symptoms, spread, egypt)) = row
        else {
            return Ok(None);
        };

        let mut steps = self.connection.prepare(
            "SELECT section, step FROM steps WHERE class_id = ?1 ORDER BY section, position",
        )?;
        let mut management = Vec::new();
        let mut treatment = Vec::new();
        for step in steps.query_map([class_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })? {
            let (section, step) = step?;
            match section.as_str() {
                "management" => management.push(step),
                "treatment" => treatment.push(step),
                _ => {}
            }
        }

        let mut source_statement = self.connection.prepare(
            "SELECT title, publisher, url FROM sources WHERE class_id = ?1 ORDER BY position",
        )?;
        let sources = source_statement
            .query_map([class_id], |row| {
                Ok(DiseaseSource {
                    title: row.get(0)?,
                    publisher: row.get(1)?,
                    url: row.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        Ok(Some(DiseaseInfo {
            name,
            crop,
            pathogen,
            healthy,
            feedback,
            about,
            symptoms,
            spread,
            egypt,
            management,
            treatment,
            sources,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn manifest_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    }

    #[test]
    fn every_bundled_class_has_guidance() {
        let db = GuidanceDb::open(&manifest_dir().join("artifacts/diseases.db"))
            .expect("committed guidance database should open");
        let classes: serde_json::Value = serde_json::from_slice(
            &std::fs::read(manifest_dir().join("artifacts/class_names.json"))
                .expect("class names should be readable"),
        )
        .expect("class names should be JSON");
        let classes = classes["classes"].as_array().expect("classes array");
        assert_eq!(classes.len(), 15);
        for class in classes {
            let class_id = class.as_str().unwrap();
            let guidance = db
                .for_class(class_id)
                .expect("lookup should succeed")
                .unwrap_or_else(|| panic!("no guidance for {class_id}"));
            assert!(!guidance.name.is_empty(), "empty name for {class_id}");
            assert!(!guidance.about.is_empty(), "empty about for {class_id}");
            assert!(!guidance.sources.is_empty(), "no sources for {class_id}");
        }
    }

    #[test]
    fn unknown_class_has_no_guidance() {
        let db = GuidanceDb::open(&manifest_dir().join("artifacts/diseases.db"))
            .expect("committed guidance database should open");
        assert!(db.for_class("Nonexistent___class").unwrap().is_none());
    }

    #[test]
    fn guidance_carries_ordered_steps_and_sources() {
        let db = GuidanceDb::open(&manifest_dir().join("artifacts/diseases.db"))
            .expect("committed guidance database should open");
        let guidance = db
            .for_class("Potato___Late_blight")
            .unwrap()
            .expect("potato late blight guidance");
        assert!(!guidance.healthy);
        assert!(!guidance.management.is_empty());
        assert!(!guidance.sources.is_empty());
        assert!(guidance.sources[0].url.starts_with("http"));
    }
}
