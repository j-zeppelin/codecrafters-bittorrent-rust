use std::{collections::BTreeMap, fs, path::PathBuf};

use anyhow::{Context, Ok};

use crate::parser::{Parser, ParserData};

pub struct Torrent {
    pub announce: reqwest::Url,
    pub info: Info,
}

pub struct Info {
    pub length: usize,
    pub name: String,
    pub plength: usize,
    pub pieces: Vec<u8>,
}

impl Torrent {
    pub fn parse<T: Into<PathBuf>>(filepath: T) -> anyhow::Result<Torrent> {
        let content = fs::read(filepath.into())?;
        let parsed_content = Parser::new(&content).parse()?;

        match parsed_content {
            crate::parser::ParserData::Dict(d) => {
                let announce = Self::get_str(&d, "announce")?;
                let info = Self::get_dict(&d, "info")?;

                let length = Self::get_num(&info, "length")? as usize;
                let name = Self::get_str(&info, "name")?;
                let plength = Self::get_num(&info, "piece length")? as usize;
                let pieces = Self::get_bytes(&info, "pieces")?;

                Ok(Self {
                    announce: reqwest::Url::parse(&announce)?,
                    info: Info {
                        length,
                        name,
                        plength,
                        pieces,
                    },
                })
            }
            other => Err(anyhow::anyhow!(format!(
                "Incorrect format when trying to parse torrent file, dict required, {} given",
                other.type_name()
            ))),
        }
    }

    fn get_str(dict: &BTreeMap<Vec<u8>, ParserData>, key: &str) -> anyhow::Result<String> {
        match dict
            .get(key.as_bytes())
            .context(format!("missing key: {key}"))?
        {
            ParserData::Str(bytes) => Ok(String::from_utf8(bytes.clone())?),
            other => Err(anyhow::anyhow!("expected str, got {}", other.type_name())),
        }
    }

    fn get_bytes(dict: &BTreeMap<Vec<u8>, ParserData>, key: &str) -> anyhow::Result<Vec<u8>> {
        match dict
            .get(key.as_bytes())
            .context(format!("missing key: {key}"))?
        {
            ParserData::Str(bytes) => Ok(bytes.to_vec()),
            other => Err(anyhow::anyhow!("expected str, got {}", other.type_name())),
        }
    }

    fn get_num(dict: &BTreeMap<Vec<u8>, ParserData>, key: &str) -> anyhow::Result<i64> {
        match dict
            .get(key.as_bytes())
            .context(format!("missing key: {key}"))?
        {
            ParserData::Number(num) => Ok(*num),
            other => Err(anyhow::anyhow!("expected str, got {}", other.type_name())),
        }
    }

    #[allow(unused)]
    fn get_list(
        dict: &BTreeMap<Vec<u8>, ParserData>,
        key: &str,
    ) -> anyhow::Result<Vec<ParserData>> {
        match dict
            .get(key.as_bytes())
            .context(format!("missing key: {key}"))?
        {
            ParserData::List(list) => Ok(list.to_vec()),
            other => Err(anyhow::anyhow!("expected str, got {}", other.type_name())),
        }
    }

    fn get_dict(
        dict: &BTreeMap<Vec<u8>, ParserData>,
        key: &str,
    ) -> anyhow::Result<BTreeMap<Vec<u8>, ParserData>> {
        match dict
            .get(key.as_bytes())
            .context(format!("missing key: {key}"))?
        {
            ParserData::Dict(dict) => Ok(dict.clone()),
            other => Err(anyhow::anyhow!("expected str, got {}", other.type_name())),
        }
    }
}
