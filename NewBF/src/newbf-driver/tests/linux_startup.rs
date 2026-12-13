//! The guard's bootstrap in a program compiled for Linux: musl's startup runs
//! the pointers of `.init_array` and never those of `.ctors`, where LLVM puts a
//! module's constructors when it is not told otherwise.

use std::process::Command;

/// The sections of a 64-bit little-endian ELF object: (name, type, size).
fn sections(elf: &[u8]) -> Vec<(String, u32, u64)> {
    let u16_at = |o: usize| u16::from_le_bytes(elf[o..o + 2].try_into().unwrap()) as usize;
    let u32_at = |o: usize| u32::from_le_bytes(elf[o..o + 4].try_into().unwrap());
    let u64_at = |o: usize| u64::from_le_bytes(elf[o..o + 8].try_into().unwrap());
    assert_eq!(&elf[..4], b"\x7fELF");
    let (table, size, count, names) = (u64_at(0x28) as usize, u16_at(0x3a), u16_at(0x3c), u16_at(0x3e));
    let strings = u64_at(table + names * size + 0x18) as usize;
    (0..count)
        .map(|i| {
            let h = table + i * size;
            let name = &elf[strings + u32_at(h) as usize..];
            let end = name.iter().position(|&b| b == 0).unwrap();
            (String::from_utf8_lossy(&name[..end]).into_owned(), u32_at(h + 4), u64_at(h + 0x20))
        })
        .collect()
}

#[test]
fn the_guard_starts_from_init_array() {
    let prog = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../beef-tests/guard-corpus/uaf_after_delete.bf");
    for arch in ["aarch64", "x86_64"] {
        let obj = std::env::temp_dir().join(format!("newbf_startup_{arch}_{}.o", std::process::id()));
        // the object is what is wanted: the driver leaves it when the link fails
        let built = Command::new(env!("CARGO_BIN_EXE_newbf-driver"))
            .env("NEWBF_TARGET", format!("{arch}-unknown-linux-musl"))
            .env("NEWBF_CC", "false")
            .args(["compile", prog, "-o"])
            .arg(obj.with_extension(""))
            .output()
            .expect("driver runs");
        let said = String::from_utf8_lossy(&built.stderr);
        assert!(said.contains("link failed"), "{arch}: {said}");
        let found = sections(&std::fs::read(&obj).expect("an object"));
        let _ = std::fs::remove_file(&obj);
        // SHT_INIT_ARRAY is 14; one pointer
        assert!(found.contains(&(".init_array".into(), 14, 8)), "{arch}: {found:?}");
        assert!(!found.iter().any(|(n, _, _)| n.contains("ctors")), "{arch}: {found:?}");
    }
}
