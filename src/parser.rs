use std::{collections::BTreeMap, fmt, str::from_utf8};

use anyhow::Context;

#[derive(Debug)]
pub enum Data {
    Number(i64),
    Str(Vec<u8>),
    List(Vec<Data>),
    Dict(BTreeMap<Vec<u8>, Data>),
}

impl fmt::Display for Data {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Data::Number(num) => write!(f, "{num}"),
            Data::Str(bytes) => write!(f, "\"{}\"", String::from_utf8_lossy(bytes)),
            Data::List(items) => {
                write!(f, "[")?;
                for (idx, item) in items.iter().enumerate() {
                    if idx > 0 {
                        write!(f, ", ")?;
                    }

                    write!(f, "{item}")?;
                }
                write!(f, "]")
            }
            Data::Dict(map) => {
                write!(f, "{{")?;

                for (idx, (k, v)) in map.iter().enumerate() {
                    if idx > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}: {v}", String::from_utf8_lossy(k))?;
                }
                write!(f, "}}")
            }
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

    pub fn parse(&mut self) -> anyhow::Result<Data> {
        let Some(next) = self.peek_next() else {
            return Err(anyhow::anyhow!("got empty string"));
        };

        match next {
            b'i' => self.parse_int(),
            b'0'..=b'9' => self.parse_string(),
            b'l' => todo!(),
            b'd' => todo!(),
            other => Err(anyhow::anyhow!(format!(
                "Unexpected character: {}",
                other as char
            ))),
        }
    }

    fn parse_int(&mut self) -> anyhow::Result<Data> {
        self.pos += 1;
        let end_idx = self.find_idx(b'e')?;
        let num: i64 = from_utf8(&self.data[self.pos..end_idx])
            .context(format!("invalid utf-8 in int"))?
            .parse()?;

        self.pos += end_idx + 1;
        Ok(Data::Number(num))
    }

    fn parse_string(&mut self) -> anyhow::Result<Data> {
        let colon_idx = self.find_idx(b':')?;
        let start_idx = colon_idx + 1;

        let len: usize = from_utf8(&self.data[self.pos..colon_idx])
            .context("invalid utf-8 in int")?
            .parse()?;

        let str = &self.data[start_idx..(start_idx + len)];

        self.pos += start_idx + len;

        Ok(Data::Str(str.to_vec()))
    }
}
