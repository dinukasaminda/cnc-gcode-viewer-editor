use crate::{Error, Result};
use dpo_core::PrinterProfile;
use std::path::Path;

pub const MAX_PRINTER_PROFILE_BYTES: usize = 64 * 1024;

/// Immutable parsed profile and exact input identity. Hash identifies bytes, not
/// manufacturer authenticity or semantic equivalence between differently formatted JSON.
#[derive(Debug)]
pub struct LoadedPrinterProfile {
    profile: PrinterProfile,
    source_bytes: Vec<u8>,
    sha256: String,
}

impl LoadedPrinterProfile {
    pub fn profile(&self) -> &PrinterProfile {
        &self.profile
    }
    pub fn source_bytes(&self) -> &[u8] {
        &self.source_bytes
    }
    pub fn sha256(&self) -> &str {
        &self.sha256
    }
}

/// Read at most 64 KiB from a regular file. No inheritance, external resources,
/// scripts or slicer directives are resolved or executed.
pub fn load_printer_profile(path: &Path) -> Result<LoadedPrinterProfile> {
    let bytes = crate::read_bounded(path, MAX_PRINTER_PROFILE_BYTES)?;
    parse_printer_profile(&bytes)
}

pub fn parse_printer_profile(bytes: &[u8]) -> Result<LoadedPrinterProfile> {
    if bytes.len() > MAX_PRINTER_PROFILE_BYTES {
        return Err(Error::Limit("printer profile bytes"));
    }
    let profile: PrinterProfile =
        serde_json::from_slice(bytes).map_err(Error::PrinterProfileJson)?;
    profile.validate()?;
    Ok(LoadedPrinterProfile {
        profile,
        source_bytes: bytes.to_vec(),
        sha256: crate::sha256(bytes),
    })
}
