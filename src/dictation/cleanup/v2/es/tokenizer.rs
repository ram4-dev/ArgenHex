use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize)]
struct File {
    #[serde(default)]
    added_tokens: Vec<Added>,
    model: Model,
}

#[derive(Deserialize)]
struct Added {
    id: u32,
    content: String,
}

#[derive(Deserialize)]
struct Model {
    #[serde(rename = "type")]
    kind: String,
    vocab: HashMap<String, u32>,
    #[serde(default)]
    merges: Vec<Merge>,
    #[serde(default)]
    unk_token: Option<String>,
    #[serde(default)]
    byte_fallback: bool,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Merge {
    Pair(Vec<String>),
    Line(String),
}

pub struct Tokenizer {
    vocab: HashMap<String, u32>,
    ranks: HashMap<String, u32>,
    added: HashMap<String, u32>,
    unk_id: u32,
    byte_fallback: bool,
}

impl Tokenizer {
    pub fn from_json(json: &str) -> Result<Self, String> {
        let file: File = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if file.model.kind != "BPE" {
            return Err(format!("unsupported tokenizer type {}", file.model.kind));
        }
        let mut ranks = HashMap::with_capacity(file.model.merges.len());
        for (rank, merge) in file.model.merges.into_iter().enumerate() {
            let (a, b) = match merge {
                Merge::Pair(pair) if pair.len() == 2 => (pair[0].clone(), pair[1].clone()),
                Merge::Pair(pair) => {
                    return Err(format!("invalid merge with {} pieces", pair.len()));
                }
                Merge::Line(line) => {
                    let (a, b) = line
                        .split_once(' ')
                        .ok_or_else(|| format!("invalid merge {line:?}"))?;
                    (a.to_owned(), b.to_owned())
                }
            };
            ranks.entry(format!("{a}\u{0}{b}")).or_insert(rank as u32);
        }
        let unk = file.model.unk_token.as_deref().unwrap_or("<unk>");
        let unk_id = file.model.vocab.get(unk).copied().unwrap_or(0);
        let added = file
            .added_tokens
            .into_iter()
            .map(|token| (token.content, token.id))
            .collect();
        Ok(Self {
            vocab: file.model.vocab,
            ranks,
            added,
            unk_id,
            byte_fallback: file.model.byte_fallback,
        })
    }

    pub fn word(&self, word: &str) -> Vec<u32> {
        if let Some(&id) = self.added.get(word) {
            return vec![id];
        }
        let mut text: String = word
            .chars()
            .map(|c| if c == ' ' { '▁' } else { c })
            .collect();
        if !text.starts_with('▁') {
            text.insert(0, '▁');
        }
        let mut symbols: Vec<String> = Vec::with_capacity(text.len());
        for ch in text.chars() {
            let s = ch.to_string();
            if self.vocab.contains_key(&s) {
                symbols.push(s);
            } else if self.byte_fallback {
                let mut buffer = [0u8; 4];
                for byte in ch.encode_utf8(&mut buffer).as_bytes() {
                    symbols.push(format!("<0x{byte:02X}>"));
                }
            } else {
                return vec![self.unk_id];
            }
        }
        while symbols.len() > 1 {
            let mut best: Option<(u32, usize)> = None;
            for i in 0..symbols.len() - 1 {
                let key = format!("{}\u{0}{}", symbols[i], symbols[i + 1]);
                if let Some(&rank) = self.ranks.get(&key) {
                    if best.is_none_or(|(best_rank, _)| rank < best_rank) {
                        best = Some((rank, i));
                    }
                }
            }
            let Some((_, at)) = best else { break };
            let a = symbols[at].clone();
            let b = symbols[at + 1].clone();
            let merged = format!("{a}{b}");
            let mut next = Vec::with_capacity(symbols.len());
            let mut i = 0;
            while i < symbols.len() {
                if i + 1 < symbols.len() && symbols[i] == a && symbols[i + 1] == b {
                    next.push(merged.clone());
                    i += 2;
                } else {
                    next.push(symbols[i].clone());
                    i += 1;
                }
            }
            symbols = next;
        }
        symbols
            .iter()
            .map(|s| self.vocab.get(s).copied().unwrap_or(self.unk_id))
            .collect()
    }

    pub fn encode_words(&self, words: &[String], max_len: usize) -> Encoded {
        let mut ids = Vec::with_capacity(words.len() * 2 + 2);
        ids.push(2);
        let mut first = Vec::with_capacity(words.len());
        for _ in words {
            first.push(None);
        }
        for (wi, word) in words.iter().enumerate() {
            let pieces = self.word(word);
            for (pi, id) in pieces.into_iter().enumerate() {
                if ids.len() + 1 >= max_len {
                    break;
                }
                if pi == 0 && first[wi].is_none() {
                    first[wi] = Some(ids.len());
                }
                ids.push(id);
            }
        }
        ids.push(1);
        Encoded { ids, first }
    }
}

pub struct Encoded {
    pub ids: Vec<u32>,
    pub first: Vec<Option<usize>>,
}
