use std::{collections::BTreeMap, fmt, mem::discriminant, str::from_utf8};

use anyhow::Context;
use strum_macros::{Display, EnumString};

#[derive(Debug, Clone)]
pub enum ParserData {
    Number(i64),
    Str(Vec<u8>),
    List(Vec<ParserData>),
    Dict(BTreeMap<Vec<u8>, ParserData>),
}

impl fmt::Display for ParserData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParserData::Number(num) => write!(f, "{num}"),
            ParserData::Str(bytes) => write!(f, "\"{}\"", String::from_utf8_lossy(bytes)),
            ParserData::List(items) => {
                write!(f, "[")?;
                for (idx, item) in items.iter().enumerate() {
                    if idx > 0 {
                        write!(f, ",")?;
                    }

                    write!(f, "{item}")?;
                }
                write!(f, "]")
            }
            ParserData::Dict(map) => {
                write!(f, "{{")?;

                for (idx, (k, v)) in map.iter().enumerate() {
                    if idx > 0 {
                        write!(f, ",")?;
                    }
                    write!(f, "{}:{v}", String::from_utf8_lossy(k))?;
                }
                write!(f, "}}")
            }
        }
    }
}

impl ParserData {
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::Number(_) => "number",
            Self::Str(_) => "str",
            Self::List(_) => "list",
            Self::Dict(_) => "dict",
        }
    }
}

pub struct Parser<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    fn peek_next(&self) -> Option<u8> {
        self.data.get(self.pos).copied()
    }

    fn find_idx(&self, byte: u8) -> anyhow::Result<usize> {
        self.data[self.pos..]
            .iter()
            .position(|d| *d == byte)
            .map(|idx| idx + self.pos)
            .context(format!("byte not found: {}", byte as char))
    }

    pub fn parse(&mut self) -> anyhow::Result<ParserData> {
        let Some(next) = self.peek_next() else {
            return Err(anyhow::anyhow!("got empty string"));
        };

        match next {
            b'i' => self.parse_int(),
            b'0'..=b'9' => self.parse_string(),
            b'l' => self.parse_list(),
            b'd' => self.parse_dict(),
            other => Err(anyhow::anyhow!(format!(
                "Unexpected character: {}",
                other as char
            ))),
        }
    }

    fn parse_int(&mut self) -> anyhow::Result<ParserData> {
        self.pos += 1; // skip i

        let end_idx = self.find_idx(b'e')?;
        let num: i64 = from_utf8(&self.data[self.pos..end_idx])
            .context(format!("invalid utf-8 in int"))?
            .parse()?;

        self.pos = end_idx + 1; // skip e
        Ok(ParserData::Number(num))
    }

    fn parse_string(&mut self) -> anyhow::Result<ParserData> {
        let colon_idx = self.find_idx(b':')?;
        let start_idx = colon_idx + 1;

        let len: usize = from_utf8(&self.data[self.pos..colon_idx])
            .context("invalid utf-8 in int")?
            .parse()?;

        let str = &self.data[start_idx..(start_idx + len)];
        self.pos = start_idx + len;

        Ok(ParserData::Str(str.to_vec()))
    }

    fn parse_list(&mut self) -> anyhow::Result<ParserData> {
        self.pos += 1; //skip l
        let mut res: Vec<ParserData> = vec![];

        while self.peek_next() != Some(b'e') && self.data.len() != self.pos + 1 {
            res.push(self.parse()?);
        }
        self.pos += 1; // skip e

        Ok(ParserData::List(res))
    }

    fn parse_dict(&mut self) -> anyhow::Result<ParserData> {
        self.pos += 1; // skip d
        let mut res: BTreeMap<Vec<u8>, ParserData> = BTreeMap::new();

        while self.peek_next() != Some(b'e') && self.data.len() != self.pos + 1 {
            let k = self.parse()?;
            let v = self.parse()?;

            let key = match k {
                ParserData::Str(bytes) => bytes,
                _ => return Err(anyhow::anyhow!("dict key must be of type string"))?,
            };

            res.insert(key, v);
        }

        self.pos += 1; // skip e

        Ok(ParserData::Dict(res))
    }
}
