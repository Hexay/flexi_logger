//! The infix for rotated files contains an index number.
use super::{list_and_cleanup::list_of_log_and_compressed_files, InfixFilter, CURRENT_INFIX};
use crate::{writers::FileLogWriterConfig, FileSpec};
use std::cmp::max;

pub(super) fn number_infix(idx: u32) -> String {
    format!("r{idx:0>5}")
}

pub(super) fn index_for_rcurrent(
    config: &FileLogWriterConfig,
    o_index_for_rcurrent: Option<u32>,
    rotate_rcurrent: bool,
) -> Result<u32, std::io::Error> {
    // we believe what we get - but if we get nothing, we determine what's next
    // according to the filesystem
    let mut index_for_rcurrent = o_index_for_rcurrent
        .or_else(|| get_highest_index(&config.file_spec).map(|idx| idx + 1))
        .unwrap_or(0);

    if rotate_rcurrent {
        match std::fs::rename(
            config.file_spec.as_pathbuf(Some(CURRENT_INFIX)),
            config
                .file_spec
                .as_pathbuf(Some(&number_infix(index_for_rcurrent))),
        ) {
            Ok(()) => {
                index_for_rcurrent += 1;
            }
            Err(e) => {
                if e.kind() != std::io::ErrorKind::NotFound {
                    return Err(e);
                }
            }
        }
    }
    Ok(index_for_rcurrent)
}

pub(super) fn get_highest_index(file_spec: &FileSpec) -> Option<u32> {
    let mut o_highest_idx = None;
    for file in list_of_log_and_compressed_files(file_spec, &InfixFilter::Numbers) {
        let name = file.file_stem().unwrap(/*ok*/).to_string_lossy();
        let infix = if file_spec.has_basename()
            || file_spec.has_discriminant()
            || file_spec.uses_timestamp()
        {
            // infix is the last, but not the first part of the name, starts with _r
            match name.rsplit("_r").next() {
                Some(infix) => infix,
                None => continue, // ignore unexpected files
            }
        } else {
            // infix is the only part of the name, just skip over the r
            &name[1..]
        };

        // the stem of a compressed file still contains the original suffix
        let digits = infix.split('.').next().unwrap_or(infix);
        let Ok(idx) = digits.parse::<u32>() else {
            continue; // ignore unexpected files
        };
        o_highest_idx = match o_highest_idx {
            None => Some(idx),
            Some(prev) => Some(max(prev, idx)),
        };
    }
    o_highest_idx
}

#[cfg(test)]
mod test {
    use super::get_highest_index;
    use crate::FileSpec;

    #[test]
    fn test_highest_index_of_compressed_files() {
        let dir = temp_dir::TempDir::new().unwrap();
        let file_spec = FileSpec::default()
            .directory(dir.path())
            .basename("app")
            .suppress_timestamp();
        assert_eq!(get_highest_index(&file_spec), None);

        for name in ["app_r00003.log.gz", "app_r00012.log.gz"] {
            std::fs::write(dir.path().join(name), "").unwrap();
        }
        assert_eq!(get_highest_index(&file_spec), Some(12));

        std::fs::write(dir.path().join("app_r00013.log"), "").unwrap();
        assert_eq!(get_highest_index(&file_spec), Some(13));
    }
}
