#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(input) = std::str::from_utf8(data) {
        let _ = deprader::lockfile::pypi::parse_poetry_lock(input);
        let _ = deprader::lockfile::pypi::parse_pipfile_lock(input);
    }
});