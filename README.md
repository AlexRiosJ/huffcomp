# huffcomp
[![Crate](https://img.shields.io/crates/v/huffcomp.svg)](https://crates.io/crates/huffcomp)

Huffman coding program for compression and decompression of text files.

## Installation

If you're a **Rust programmer**, huffcomp can be installed with `cargo`.

```
$ cargo install huffcomp
```

## Building

huffcomp can be build from source code using the Rust compiler.

```
$ git clone https://github.com/AlexRiosJ/huffcomp.git
$ cd huffcomp
$ cargo build --release
```

## Usage

It is possible for huffcomp to compress any kind of files that have UTF-8 valid encoding. (e.g. *.txt, *.c, *.rs, *.java, *.js)

```
$ huffcomp [OPTION] [FILENAME]
```

### Options

| Option | Long form      | Description                        |
| ------ | -------------- | ---------------------------------- |
| `-c`   | `--compress`   | Compress the given text file       |
| `-d`   | `--decompress` | Decompress a valid `.huff` file    |
| `-V`   | `--version`    | Print version info and exit        |
| `-h`   | `--help`       | Print help information and exit    |

To compress the file:

```
$ huffcomp -c <filename>
```

This command will generate a HUFF file (*.huff) which will have the same name as the original but with the huffcomp extension concatenated at the end.

To decompress a file it must have this extension and be compressed by huffcomp previously.

To decompress the file:

```
$ huffcomp -d <huffcomp_file>
```

The decompressed file recovers the original name by stripping the `.huff` extension (e.g. `report.txt.huff` → `report.txt`). If a file with that name already exists, a numbered suffix is appended (e.g. `report (1).txt`) so existing files are never overwritten.

### Contribute

To contribute, please fork the [repository](https://github.com/AlexRiosJ/huffcomp). If you find any bugs, issues or suggestions, please post your Issues and create your Pull Requests.

#### Used Techniques

- Huffman Coding Tree implementation.
- Bit level operations.
- Write and read files.
