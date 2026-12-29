pub struct Config {
    pub flag: String,
    pub filename: String,
}

impl Config {
    pub fn new(args: std::env::Args) -> Result<Config, String> {
        Self::parse(args)
    }

    fn parse(args: impl ExactSizeIterator<Item = String>) -> Result<Config, String> {
        let mut args = args.skip(1);
        if args.len() > 2 {
            return Err(format!(
                "\nExpected:\n\thuffcomp [OPTION] [FILENAME]\n\nFound:\n\t{} arguments were given.\n\nSee 'huffcomp --help' for more information.\n",
                args.len()
            ));
        }

        let flag = args.next().unwrap_or_default();
        let filename = args.next().unwrap_or_default();
        if filename.is_empty()
            && matches!(flag.as_str(), "-c" | "--compress" | "-d" | "--decompress")
        {
            return Err(format!(
                "Missing FILENAME. Usage: huffcomp {} <filename>. See 'huffcomp --help'.",
                flag
            ));
        }

        Ok(Config { flag, filename })
    }
}

#[cfg(test)]
mod tests {
    use super::Config;

    fn parse(args: &[&str]) -> Result<Config, String> {
        Config::parse(args.iter().copied().map(String::from))
    }

    #[test]
    fn file_operations_require_a_filename() {
        for flag in ["-c", "--compress", "-d", "--decompress"] {
            assert_eq!(
                parse(&["huffcomp", flag]).err(),
                Some(format!(
                    "Missing FILENAME. Usage: huffcomp {} <filename>. See 'huffcomp --help'.",
                    flag
                ))
            );
        }
    }

    #[test]
    fn argument_count_excludes_the_program_name() {
        let err = parse(&["huffcomp", "-c", "first.txt", "second.txt"])
            .err()
            .unwrap();
        assert!(err.contains("3 arguments were given."), "{}", err);
    }
}
