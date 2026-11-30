use lofty::aac::AacFile;

use crate::metadata::adapters::id3v2_adapter::read_id3v2;
use crate::models::tags::{RawTagEntry, UnifiedMetadata};

pub fn read_adts_aac(file: &AacFile) -> (UnifiedMetadata, Vec<RawTagEntry>, Vec<String>) {
    if let Some(id3) = file.id3v2() {
        return read_id3v2(id3);
    }
    (UnifiedMetadata::default(), Vec::new(), Vec::new())
}
