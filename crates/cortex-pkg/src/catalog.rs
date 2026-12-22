use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
pub struct BundledPackage {
    pub name: &'static str,
    pub source: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/bundled.rs"));

const CATALOG_TSV: &str = include_str!("../../../packages/catalog.tsv");

/// Stable short hash of the embedded catalog, used to detect binary/catalog drift.
pub fn catalog_revision() -> String {
    blake3::hash(CATALOG_TSV.as_bytes()).to_hex().to_string()[..12].to_string()
}

#[derive(Clone, Copy, Debug)]
pub struct PackageRecord {
    pub name: &'static str,
    pub version: &'static str,
    pub category: &'static str,
    pub description_ar: &'static str,
    pub description_en: &'static str,
}

pub fn catalog() -> Vec<PackageRecord> {
    let mut records = Vec::new();
    for line in CATALOG_TSV.lines().skip(1) {
        let mut fields = line.split('\t');
        let (Some(name), Some(version), Some(category), Some(description_ar), Some(description_en)) = (
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
            fields.next(),
        ) else {
            continue;
        };
        records.push(PackageRecord {
            name,
            version,
            category,
            description_ar,
            description_en,
        });
    }
    records
}

pub fn source(name: &str) -> Option<&'static str> {
    BUNDLED
        .iter()
        .find(|package| package.name == name)
        .map(|package| package.source)
}

pub fn by_name() -> BTreeMap<&'static str, PackageRecord> {
    catalog()
        .into_iter()
        .map(|record| (record.name, record))
        .collect()
}
