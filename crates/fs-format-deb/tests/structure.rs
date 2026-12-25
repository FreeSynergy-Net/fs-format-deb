//! Pattern: none (test). The structural reason that no read of an archive is unbounded: only `decode.rs` names a decoder, and the tar
//! walk, the one reader of tar bytes, takes a `Bounded` and nothing else.

use std::fs;

#[test]
fn only_the_bounded_reader_names_a_decoder_and_the_walk_takes_nothing_else() {
    let src = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
    let mut seen = 0;
    for item in fs::read_dir(src).unwrap() {
        let path = item.unwrap().path();
        let text = fs::read_to_string(&path).unwrap();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        // the writer's own gzip encoder is not a reader; every reader type is named in `decode.rs` alone
        for word in [
            "GzDecoder",
            "XzReader",
            "StreamingDecoder",
            "ar::Archive",
            "tar::Archive",
            "read_to_end(&mut bytes",
        ] {
            if name != "decode.rs" {
                assert!(!text.contains(word), "{name} names {word}");
            }
        }
        if name == "tar_walk.rs" {
            assert!(text.contains("stream: &mut Bounded<'_>"));
            assert!(
                !text.contains("&mut dyn Read,\n    limits"),
                "the walk must not take a plain reader"
            );
            seen += 1;
        }
    }
    assert_eq!(seen, 1);
}
