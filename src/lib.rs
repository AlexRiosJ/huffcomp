use std::char;
use std::collections::HashMap;
use std::error::Error;
use std::fs;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

mod huffman_tree;
use huffman_tree::node::NodeType::Character;
use huffman_tree::HuffmanTree;
pub mod config;
use config::Config;
mod errors;
use errors::InputError;

/// Packs a stream of bits into bytes using a small accumulator, MSB-first
/// within each byte. The final partial byte is right-padded with zero bits,
/// matching the format expected by `decompress`.
struct BitWriter {
    bytes: Vec<u8>,
    current: u8,
    nbits: u8,
    total_bits: usize,
}

impl BitWriter {
    fn new() -> BitWriter {
        BitWriter {
            bytes: Vec::new(),
            current: 0,
            nbits: 0,
            total_bits: 0,
        }
    }

    fn write_bit(&mut self, bit: u8) {
        self.current = (self.current << 1) | (bit & 1);
        self.nbits += 1;
        self.total_bits += 1;
        if self.nbits == 8 {
            self.bytes.push(self.current);
            self.current = 0;
            self.nbits = 0;
        }
    }

    fn write_code(&mut self, bits: u64, len: u8) {
        for i in (0..len).rev() {
            self.write_bit(((bits >> i) & 1) as u8);
        }
    }

    fn finish(mut self) -> (Vec<u8>, usize) {
        if self.nbits > 0 {
            self.current <<= 8 - self.nbits;
            self.bytes.push(self.current);
        }
        (self.bytes, self.total_bits)
    }
}

pub fn run(config: Config) -> Result<(), String> {
    match &config.flag[..] {
        "-c" | "--compress" => {
            if let Err(err) = compress(config.filename) {
                return Err(err.to_string());
            }
            Ok(())
        }
        "-d" | "--decompress" => {
            if let Err(err) = decompress(config.filename) {
                return Err(err.to_string());
            }
            Ok(())
        }
        "-V" | "--version" => {
            print_version_message();
            Ok(())
        }
        "-h" | "--help" | "" => {
            print_help_message();
            Ok(())
        }
        _ => {
            let error_message = format!("\n\tFound argument '{}' which wasn't expected\n\nSee 'huffcomp --help' for more information.\n", config.flag);
            Err(error_message)
        }
    }
}

/// Encodes UTF-8 `contents` into the in-memory `.huff` payload without touching
/// the filesystem. The returned bytes use the same layout `compress` writes to
/// disk: `[tree_size: u64 BE][tree bytes][total_bits: u64 BE][packed bytes]`.
///
/// Returns an error for empty input, matching the file-based path.
pub fn compress_bytes(contents: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    if contents.is_empty() {
        let error_message = String::from("File must not be empty");
        return Err(Box::new(InputError(error_message)));
    }

    // Generate characters' frequency map with contents.
    let freq_map = huffman_tree::char_freq(contents);

    // Create tree with characters' frequency map.
    let tree = HuffmanTree::new(&freq_map);

    // Serialize HuffmanTree struct.
    let tree_bytes: Vec<u8> = bincode::serialize(&tree)?;
    let tree_size = tree_bytes.len().to_be_bytes();

    // Create and fill the code table map.
    let mut code_table: HashMap<u32, (u64, u8)> = HashMap::new();
    huffman_tree::fill_code_table(&mut code_table, &tree);

    // Pack the encoded bits directly into bytes without an intermediate
    // '0'/'1' String, keeping only a small bit accumulator in memory.
    let mut writer = BitWriter::new();
    for c in contents.chars() {
        let (bits, len) = *code_table.get(&(c as u32)).unwrap();
        writer.write_code(bits, len);
    }
    let (encoded_bytes, total_bits) = writer.finish();

    let mut payload: Vec<u8> = Vec::with_capacity(16 + tree_bytes.len() + encoded_bytes.len());
    payload.extend_from_slice(&tree_size);
    payload.extend_from_slice(&tree_bytes);
    payload.extend_from_slice(&total_bits.to_be_bytes());
    payload.extend_from_slice(&encoded_bytes);

    Ok(payload)
}

/// Decodes an in-memory `.huff` payload (as produced by `compress_bytes`) back
/// into the original UTF-8 `String`, without touching the filesystem.
pub fn decompress_bytes(encoded: &[u8]) -> Result<String, Box<dyn Error>> {
    if encoded.len() < 16 {
        let error_message = String::from("Invalid or truncated huff payload.\n");
        return Err(Box::new(InputError(error_message)));
    }

    let mut tree_size: [u8; 8] = [0; 8];
    tree_size.copy_from_slice(&encoded[0..8]);
    let tree_size_value = usize::from_be_bytes(tree_size);

    if encoded.len() < tree_size_value + 16 {
        let error_message = String::from("Invalid or truncated huff payload.\n");
        return Err(Box::new(InputError(error_message)));
    }

    let tree_encoded = &encoded[8..(tree_size_value + 8)];
    let tree: HuffmanTree = bincode::deserialize(tree_encoded)?;
    let mut node = tree.get_root();

    let mut bits_to_decode: [u8; 8] = [0; 8];
    bits_to_decode.copy_from_slice(&encoded[(tree_size_value + 8)..(tree_size_value + 16)]);
    let bits_to_decode = usize::from_be_bytes(bits_to_decode);

    let bytes_encoded = &encoded[(tree_size_value + 16)..];

    let mut output_string = String::from("");

    let mut bit_counter = 0;
    for byte in bytes_encoded {
        for i in 0..8 {
            let mask = 0x80 >> i;
            let bit = (mask & byte) >> (7 - i);

            if let (Some(left), Some(right)) = (&node.left, &node.right) {
                node = if bit == 1 { right } else { left };
                if node.left.is_none() {
                    if let Character(character) = node.value {
                        let chars = char::from_u32(character).unwrap();
                        output_string.push(chars);
                    }
                    node = tree.get_root();
                }
            }

            bit_counter += 1;
            if bit_counter == bits_to_decode {
                break;
            }
        }
    }

    Ok(output_string)
}

fn compress(filename: String) -> Result<(), Box<dyn Error>> {
    let contents = fs::read_to_string(&filename)?;

    let payload = compress_bytes(&contents)?;

    // Create output file.
    let output_filename = format!("{}.huff", filename);
    let mut output_file = File::create(&output_filename)?;

    println!("Compressing '{}'. . .", filename);

    output_file.write_all(&payload)?;

    println!("Compression finished!");
    println!("Output file: {}", output_filename);

    Ok(())
}

fn decompress(filename: String) -> Result<(), Box<dyn Error>> {
    let filename_extension = Path::new(&filename).extension();

    match filename_extension {
        Some(ext) => {
            if ext != "huff" {
                let error_message = format!(
                    "Invalid file extension.\nExpected: \"huff\"\nFound: \"{}\"\n",
                    ext.to_str().unwrap_or("none"),
                );
                return Err(Box::new(InputError(error_message)));
            }
        }
        None => {
            let error_message = String::from("File must have \"huff\" extension.\n");
            return Err(Box::new(InputError(error_message)));
        }
    }

    let encoded = fs::read(&filename)?;

    if encoded.is_empty() {
        let error_message = String::from("File must not be empty");
        return Err(Box::new(InputError(error_message)));
    }

    println!("Decompressing '{}'. . .", filename);

    let output_string = decompress_bytes(&encoded)?;

    let output_filename = unique_output_path(decompressed_output_name(&filename));
    let mut output_file = File::create(&output_filename)?;
    output_file.write_all(output_string.as_bytes())?;

    println!("Decompression finished!");
    println!("Output file: {}", output_filename);

    Ok(())
}

/// Derives the decompressed output filename from a `.huff` input by stripping
/// the `.huff` extension, recovering the original name (e.g.
/// `report.txt.huff` -> `report.txt`). Falls back to a sensible default when the
/// stripped name would be empty.
fn decompressed_output_name(filename: &str) -> String {
    let stripped = Path::new(filename).with_extension("");
    let name = stripped.to_string_lossy().to_string();
    if name.is_empty() {
        String::from("decompressed.txt")
    } else {
        name
    }
}

/// Returns a path that does not collide with an existing file. If `desired`
/// already exists, appends ` (1)`, ` (2)`, ... before the extension until a free
/// name is found.
fn unique_output_path(desired: String) -> String {
    if !Path::new(&desired).exists() {
        return desired;
    }

    let path = Path::new(&desired);
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let ext = path.extension().map(|s| s.to_string_lossy().to_string());
    let parent = path.parent();

    for n in 1.. {
        let candidate_name = match &ext {
            Some(e) => format!("{} ({}).{}", stem, n, e),
            None => format!("{} ({})", stem, n),
        };
        let candidate = match parent {
            Some(p) if !p.as_os_str().is_empty() => p.join(&candidate_name),
            _ => PathBuf::from(&candidate_name),
        };
        if !candidate.exists() {
            return candidate.to_string_lossy().to_string();
        }
    }

    unreachable!()
}

fn print_help_message() {
    const DESCRIPTION: &str = env!("CARGO_PKG_DESCRIPTION");
    println!("{}", DESCRIPTION);
    println!();
    println!("USAGE:");
    println!("\thuffcomp [OPTION] [FILENAME]");
    println!();
    println!("OPTIONS:");
    println!("\t-c, --compress\t\tCompress the given text file");
    println!("\t-d, --decompress\tDecompress a valid .huff file");
    println!("\t-V, --version\t\tPrint version info and exit");
    println!();
}

fn print_version_message() {
    const VERSION: &str = env!("CARGO_PKG_VERSION");
    const NAME: &str = env!("CARGO_PKG_NAME");
    println!("{} {}", NAME, VERSION);
}

#[cfg(test)]
mod tests {
    use super::*;
    use huffman_tree::HuffmanTree;

    #[test]
    fn bitwriter_packs_msb_first_and_pads() {
        let mut w = BitWriter::new();
        w.write_code(0b101, 3);
        w.write_code(0b11, 2);
        let (bytes, total_bits) = w.finish();

        // 5 bits written: 1 0 1 1 1 -> padded to 1011_1000 = 0xB8
        assert_eq!(total_bits, 5);
        assert_eq!(bytes, vec![0b1011_1000]);
    }

    #[test]
    fn bitwriter_full_byte_has_no_padding() {
        let mut w = BitWriter::new();
        w.write_code(0b1010_0110, 8);
        let (bytes, total_bits) = w.finish();

        assert_eq!(total_bits, 8);
        assert_eq!(bytes, vec![0b1010_0110]);
    }

    #[test]
    fn bitwriter_spans_multiple_bytes() {
        let mut w = BitWriter::new();
        // 12 bits -> 2 bytes, last one right-padded.
        w.write_code(0b1111_0000_1010, 12);
        let (bytes, total_bits) = w.finish();

        assert_eq!(total_bits, 12);
        assert_eq!(bytes, vec![0b1111_0000, 0b1010_0000]);
    }

    fn is_prefix(a: (u64, u8), b: (u64, u8)) -> bool {
        // Is code `a` a prefix of code `b`?
        let (abits, alen) = a;
        let (bbits, blen) = b;
        alen <= blen && (bbits >> (blen - alen)) == abits
    }

    #[test]
    fn code_table_is_prefix_free_with_positive_lengths() {
        let mut freq_map: HashMap<u32, u32> = HashMap::new();
        let symbols: [(char, u32); 4] = [('a', 5), ('b', 2), ('c', 1), ('d', 1)];
        for &(ch, freq) in symbols.iter() {
            freq_map.insert(ch as u32, freq);
        }
        let tree = HuffmanTree::new(&freq_map);

        let mut code_table: HashMap<u32, (u64, u8)> = HashMap::new();
        huffman_tree::fill_code_table(&mut code_table, &tree);

        assert_eq!(code_table.len(), 4);
        for &(_, len) in code_table.values() {
            assert!(len > 0, "multi-symbol codes must be non-empty");
        }

        let codes: Vec<(u64, u8)> = code_table.values().cloned().collect();
        for i in 0..codes.len() {
            for j in 0..codes.len() {
                if i != j {
                    assert!(!is_prefix(codes[i], codes[j]), "codes must be prefix-free");
                }
            }
        }
    }

    #[test]
    fn tree_is_optimal_higher_freq_has_shorter_or_equal_code() {
        // Regression test for the BinaryHeap max-heap bug: an optimal Huffman
        // tree must never assign a longer code to a more frequent symbol.
        let symbols: [(char, u32); 4] = [('a', 5), ('b', 2), ('c', 1), ('d', 1)];

        let mut freq_map: HashMap<u32, u32> = HashMap::new();
        for &(ch, freq) in symbols.iter() {
            freq_map.insert(ch as u32, freq);
        }
        let tree = HuffmanTree::new(&freq_map);

        let mut code_table: HashMap<u32, (u64, u8)> = HashMap::new();
        huffman_tree::fill_code_table(&mut code_table, &tree);

        for &(x, fx) in symbols.iter() {
            for &(y, fy) in symbols.iter() {
                let (_, len_x) = code_table[&(x as u32)];
                let (_, len_y) = code_table[&(y as u32)];
                if fx >= fy {
                    assert!(
                        len_x <= len_y,
                        "symbol '{}' (freq {}) must not have a longer code than '{}' (freq {}): {} vs {}",
                        x, fx, y, fy, len_x, len_y
                    );
                }
            }
        }

        // For this input the optimal code lengths are a:1, b:2, c:3, d:3.
        assert_eq!(code_table[&('a' as u32)].1, 1);
        assert_eq!(code_table[&('b' as u32)].1, 2);
        assert_eq!(code_table[&('c' as u32)].1, 3);
        assert_eq!(code_table[&('d' as u32)].1, 3);
    }

    #[test]
    fn decompressed_output_name_strips_huff_extension() {
        assert_eq!(decompressed_output_name("report.txt.huff"), "report.txt");
        assert_eq!(decompressed_output_name("archive.huff"), "archive");
        assert_eq!(
            decompressed_output_name("dir/data.csv.huff"),
            "dir/data.csv"
        );
    }

    #[test]
    fn decompressed_output_name_falls_back_when_empty() {
        assert_eq!(decompressed_output_name(""), "decompressed.txt");
    }

    #[test]
    fn single_distinct_character_file_round_trips() {
        // Regression test for the data-loss bug: a file containing a single
        // distinct character used to decompress to an empty file.
        let mut dir = std::env::temp_dir();
        dir.push(format!("huffcomp_single_{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();

        let input_path = dir.join("single.txt");
        let original = "aaaaaa";
        fs::write(&input_path, original).unwrap();

        let input = input_path.to_str().unwrap().to_string();
        compress(input.clone()).unwrap();

        let huff = format!("{}.huff", input);
        decompress(huff.clone()).unwrap();

        // Decompression strips the `.huff` extension to recover the original
        // name. Since `single.txt` still exists, collision handling writes to
        // `single (1).txt`.
        let decoded_path = dir.join("single (1).txt");
        let decoded = fs::read_to_string(&decoded_path).unwrap();
        assert_eq!(decoded, original);

        fs::remove_dir_all(&dir).ok();
    }
}
