use std::{env, fs, io};

fn parse_key(text: &str) -> Option<String> {
    text.trim_start_matches('\u{feff}')
        .lines()
        .find_map(|line| {
            let line = line.trim_start();
            let (name, value) = line
                .strip_prefix("export ")
                .unwrap_or(line)
                .split_once('=')?;
            if name.trim() != "DEEPSEEK_API_KEY" {
                return None;
            }
            let value = value
                .split('#')
                .next()?
                .trim()
                .trim_matches(['\'', '"'])
                .trim();
            (!value.is_empty()).then(|| value.to_owned())
        })
}

pub fn deepseek_key() -> io::Result<Option<String>> {
    if let Ok(key) = env::var("DEEPSEEK_API_KEY") {
        return Ok((!key.trim().is_empty()).then(|| key.trim().to_owned()));
    }
    match fs::read_to_string(".env") {
        Ok(text) => Ok(parse_key(&text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_reads_assistant_key() {
        assert_eq!(
            parse_key("# DEEPSEEK_API_KEY=test\nOTHER=abc\nDEEPSEEK_API_KEY = 'example' # ok\r\n")
                .as_deref(),
            Some("example")
        );
        assert_eq!(
            parse_key("export DEEPSEEK_API_KEY=\"test\"").as_deref(),
            Some("test")
        );
        assert_eq!(parse_key("DEEPSEEK_API_KEY=   \n"), None);
        assert_eq!(parse_key("OH_BIND=localhost"), None);
    }
}
