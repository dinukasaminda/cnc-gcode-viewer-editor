//! Explicit, read-only migration of schema-1 manifests to schema 2.
use crate::{Error, Result};
use dpo_core::{Project, RegionMask, SourceAsset, ValidationError, SCHEMA_VERSION};
use serde::Deserialize;

#[derive(Deserialize)]
struct Version {
    schema_version: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LegacyProject {
    schema_version: u32,
    name: String,
    source: SourceAsset,
    regions: Vec<RegionMask>,
}

pub(crate) fn decode(bytes: &[u8]) -> Result<Project> {
    let version: Version = serde_json::from_slice(bytes)?;
    let project = match version.schema_version {
        1 => {
            let legacy: LegacyProject = serde_json::from_slice(bytes)?;
            debug_assert_eq!(legacy.schema_version, 1);
            Project {
                schema_version: SCHEMA_VERSION,
                name: legacy.name,
                source: legacy.source,
                regions: legacy.regions,
                face_sets: Vec::new(),
            }
        }
        SCHEMA_VERSION => serde_json::from_slice(bytes)?,
        version => {
            return Err(Error::Validation(ValidationError(format!(
                "unsupported schema version {version}"
            ))))
        }
    };
    project.validate()?;
    Ok(project)
}
