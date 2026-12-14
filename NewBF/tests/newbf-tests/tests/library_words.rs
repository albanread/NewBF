//! N46: the corlib's files that a program is compiled without unless its text
//! has one of a few words (`newbf_corlib::left_out_unless`). One that uses
//! another must bring that along: each word by itself, in a program that names
//! nothing else, must compile. (`SHA256` did not without `MD5`.)

use newbf_lexer::FileId;
use newbf_parser::parse_file;
use newbf_sema::SourceFile;

fn errors(word: &str) -> Vec<String> {
    // (Only a comment of `//` does not count.)
    let src = format!("using System;\nclass Program {{ public static int32 Main() {{ return 0; /* {word} */ }} }}\n");
    let (unit, diags) = parse_file(&src, FileId(0));
    assert!(diags.is_empty(), "{word}: {diags:?}");
    let files = [SourceFile { file: FileId(0), src: &src, unit: &unit, name: "word.bf" }];
    match newbf_comptime::run_emission(&files) {
        Ok((_, emit)) => emit.diagnostics,
        Err(e) => vec![e.to_string()],
    }
}

#[test]
fn each_word_brings_all_that_it_needs() {
    let mut words: Vec<&str> =
        newbf_corlib::prelude().iter().filter_map(|f| newbf_corlib::left_out_unless(f.0)).flatten().chain(newbf_corlib::UNUSED_METHODS).copied().collect();
    words.sort_unstable();
    words.dedup();
    assert!(words.len() > 200);
    let wrong: Vec<String> = std::thread::scope(|s| {
        let parts: Vec<_> = words
            .chunks(words.len().div_ceil(3))
            .map(|part| {
                let look = move || part.iter().filter_map(|w| errors(w).first().map(|e| format!("{w}: {e}"))).collect::<Vec<_>>();
                std::thread::Builder::new().stack_size(8 << 20).spawn_scoped(s, look).unwrap()
            })
            .collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect()
    });
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
