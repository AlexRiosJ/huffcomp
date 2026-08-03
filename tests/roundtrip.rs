//! Integration round-trip tests for the pure in-memory codec API.
//!
//! Each test asserts `decompress_bytes(compress_bytes(x)) == x` for a class of
//! inputs, without touching the filesystem.

use huffcomp::{compress_bytes, decompress_bytes};

/// Compress then decompress `input` and assert the result matches exactly.
fn assert_round_trips(input: &str) {
    let encoded = compress_bytes(input).expect("compression should succeed");
    let decoded = decompress_bytes(&encoded).expect("decompression should succeed");
    assert_eq!(decoded, input, "round-trip must reproduce the original input");
}

#[test]
fn empty_input_errors_cleanly() {
    let result = compress_bytes("");
    assert!(
        result.is_err(),
        "compressing an empty input must return an error, not a valid payload"
    );
}

#[test]
fn ascii_text_round_trips() {
    assert_round_trips("The quick brown fox jumps over the lazy dog.");
}

#[test]
fn two_distinct_chars_round_trip() {
    assert_round_trips("abababababbbaaab");
}

#[test]
fn multibyte_utf8_round_trips() {
    assert_round_trips("café résumé naïve — 日本語 — Ω≈ç√ — 😀🚀🎉");
}

#[test]
fn control_and_newline_chars_round_trip() {
    assert_round_trips("line1\nline2\r\nline3\0end\ttab");
}

#[test]
fn larger_document_round_trips() {
    let paragraph = "Huffman coding assigns shorter codes to more frequent symbols, \
                     yielding a prefix-free, optimal-length encoding for a given \
                     frequency distribution.\n";
    let large: String = paragraph.repeat(200); // a few KB of text
    assert_round_trips(&large);
}

// --- Known bug #2: single distinct character decompresses to empty output ---
// These assert the *correct* expected behavior and are ignored until #2 is fixed.
// See: https://github.com/AlexRiosJ/huffcomp/issues/2

#[test]
#[ignore = "known bug #2: single-distinct-character files decompress to empty output"]
fn single_character_round_trips() {
    assert_round_trips("a");
}

#[test]
#[ignore = "known bug #2: single-distinct-character files decompress to empty output"]
fn repeated_single_character_round_trips() {
    assert_round_trips("aaaa");
}
