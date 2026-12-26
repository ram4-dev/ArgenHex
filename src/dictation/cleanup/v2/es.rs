//! Spanish/Rioplatense cleanup tagger: the mmBERT token classifier plus the
//! Rust post-processing port (`tokutil`) that runs inside Hex natively.
pub(super) mod tokenizer;
pub(super) mod tokutil;

use std::path::{Path, PathBuf};
use std::time::Instant;

use serde::Deserialize;

use super::super::guard::ProtectedTerms;
use super::super::stage::Skip;
use tokutil::Label;

pub(super) const PACKAGE: &str = "CleanupTaggerES.mlpackage";
const ONNX_INT8: &str = "cleanup_tagger_es.int8.onnx";
const ONNX_FP32: &str = "cleanup_tagger_es.onnx";
/// Linear projections behind dynamically quantized MatMuls in the INT8 export:
/// four per layer (Wqkv, Wo, Wi, Wo), plus the head dense layer and classifier.
const ONNX_INT8_FOLDS: usize = 90;
const TOKENIZER: &str = "tokenizer.json";
const RUNTIME: &str = "runtime.json";

#[derive(Clone, Debug, Deserialize)]
pub(super) struct Config {
    pub schema_version: u32,
    pub max_seq_len: usize,
    #[serde(default)]
    pub labels: Option<Vec<String>>,
}

impl Config {
    pub fn parse(json: &str) -> Result<Self, String> {
        let config: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if config.schema_version != 4 {
            return Err("cleanup ES requires schema_version 4".into());
        }
        if !(5..=512).contains(&config.max_seq_len) {
            return Err("cleanup ES max_seq_len must be 5..512".into());
        }
        if let Some(labels) = &config.labels {
            let expected = ["KEEP", "FILLER", "RESTART", "CUE"];
            if !labels.iter().map(String::as_str).eq(expected) {
                return Err("cleanup ES labels do not match decoder".into());
            }
        }
        Ok(config)
    }
}

/// The default folder for the Spanish bundle: an explicit override, or
/// `<models>/cleanup-es`.
pub(super) fn folder() -> color_eyre::eyre::Result<PathBuf> {
    for key in ["HEX_CLEANUP_ES_MODEL_DIR", "HEX_CLEANUP_MODEL_DIR"] {
        if let Some(value) = std::env::var_os(key).filter(|value| !value.is_empty()) {
            return Ok(PathBuf::from(value));
        }
    }
    Ok(crate::transcription::models::models_dir()?.join("cleanup-es"))
}

pub(super) fn uses_default_folder() -> bool {
    ["HEX_CLEANUP_ES_MODEL_DIR", "HEX_CLEANUP_MODEL_DIR"]
        .iter()
        .all(|key| std::env::var_os(key).is_none_or(|folder| folder.is_empty()))
}

pub(super) fn is_installed(folder: &Path) -> bool {
    let Ok(json) = std::fs::read_to_string(folder.join(RUNTIME)) else {
        return false;
    };
    if Config::parse(&json).is_err() || !folder.join(TOKENIZER).is_file() {
        return false;
    }
    folder.join(PACKAGE).is_dir() || onnx_path(folder).is_some()
}

fn onnx_path(folder: &Path) -> Option<PathBuf> {
    let int8 = folder.join(ONNX_INT8);
    if int8.is_file() {
        return Some(int8);
    }
    let fp32 = folder.join(ONNX_FP32);
    fp32.is_file().then_some(fp32)
}

enum Backend {
    #[cfg(target_os = "macos")]
    CoreMl(super::super::tagger::Loaded),
    Onnx(super::onnx::Loaded),
}

pub(super) struct Runtime {
    tokenizer: tokenizer::Tokenizer,
    config: Config,
    backend: Backend,
}

impl Runtime {
    pub fn load(folder: &Path) -> Result<Self, Skip> {
        let read = |name: &str| {
            std::fs::read_to_string(folder.join(name)).map_err(|e| Skip::Failed(e.to_string()))
        };
        let config = Config::parse(&read(RUNTIME)?).map_err(Skip::Failed)?;
        let tokenizer = tokenizer::Tokenizer::from_json(&read(TOKENIZER)?).map_err(Skip::Failed)?;
        #[cfg(target_os = "macos")]
        if folder.join(PACKAGE).is_dir() {
            use super::super::tagger::{compile, load};
            let compiled = super::runtime::compiled_for(folder, PACKAGE, compile)?;
            let model = load(&compiled).map_err(|error| {
                let _ = std::fs::remove_dir_all(&compiled);
                Skip::Failed(error)
            })?;
            let loaded = Self {
                tokenizer,
                config,
                backend: Backend::CoreMl(model),
            };
            loaded
                .score_line("A ver, probando el limpiador.", None)
                .map_err(Skip::Failed)?;
            return Ok(loaded);
        }
        let path = onnx_path(folder).ok_or_else(|| {
            Skip::Failed("the Spanish cleanup bundle has no model package or ONNX export".into())
        })?;
        let folds = path.ends_with(".int8.onnx").then_some(ONNX_INT8_FOLDS);
        let model =
            super::onnx::Loaded::with_heads(&path, &["logits"], folds).map_err(Skip::Failed)?;
        let loaded = Self {
            tokenizer,
            config,
            backend: Backend::Onnx(model),
        };
        loaded
            .score_line("A ver, probando el limpiador.", None)
            .map_err(Skip::Failed)?;
        Ok(loaded)
    }

    pub fn score_line(&self, text: &str, deadline: Option<Instant>) -> Result<Vec<Label>, String> {
        let tokens = tokutil::tokenize(text);
        if tokens.is_empty() {
            return Ok(Vec::new());
        }
        let chunks: Vec<&[String]> = if tokens.len() <= 480 {
            vec![&tokens[..]]
        } else {
            tokens.chunks(400).collect()
        };
        let mut labels = Vec::with_capacity(tokens.len());
        for chunk in chunks {
            if deadline.is_some_and(|d| Instant::now() >= d) {
                return Err("cleanup deadline expired".into());
            }
            let encoded = self.tokenizer.encode_words(chunk, self.config.max_seq_len);
            let ids: Vec<i32> = encoded.ids.iter().map(|&id| id as i32).collect();
            let rows: Vec<[f32; 4]> = match &self.backend {
                #[cfg(target_os = "macos")]
                Backend::CoreMl(model) => core_ml(model, &ids)?,
                Backend::Onnx(model) => {
                    let heads = super::onnx::run_heads(model, &ids, &[4])?;
                    heads[0]
                        .chunks_exact(4)
                        .map(|row| [row[0], row[1], row[2], row[3]])
                        .collect()
                }
            };
            if rows.len() != ids.len() || rows.iter().flatten().any(|v| !v.is_finite()) {
                return Err("cleanup ES returned invalid logits".into());
            }
            for position in encoded.first {
                labels.push(match position {
                    Some(at) => argmax(&rows[at]),
                    None => Label::Keep,
                });
            }
            if deadline.is_some_and(|d| Instant::now() >= d) {
                return Err("cleanup deadline expired".into());
            }
        }
        Ok(labels)
    }
}

pub(super) fn argmax(logits: &[f32; 4]) -> Label {
    let mut best = 0;
    for i in 1..4 {
        if logits[i] > logits[best] {
            best = i;
        }
    }
    match best {
        0 => Label::Keep,
        1 => Label::Filler,
        2 => Label::Restart,
        _ => Label::Cue,
    }
}

pub(super) fn apply(
    tokens: &[String],
    raw: &[Label],
    protected: &ProtectedTerms,
) -> (String, Vec<super::decode::Action>, usize) {
    let smooth = tokutil::smooth_labels(tokens, raw);
    let mut safe = tokutil::safe_labels(tokens, &smooth);
    let restored = keep_protected(tokens, &mut safe, protected);
    let text = tokutil::cleanup_text(tokens, &safe);
    let actions = safe
        .iter()
        .map(|label| match label {
            Label::Keep => super::decode::Action::Keep,
            Label::Filler => super::decode::Action::DeleteFiller,
            Label::Restart => super::decode::Action::DeleteRestart,
            Label::Cue => super::decode::Action::DeleteCorrection,
        })
        .collect();
    (text, actions, restored)
}

/// Keeps every deletion that would lose a vocabulary term, whole, and answers
/// how many terms that kept: part of one ("Usá npm" from "Usá pnpm, no npm")
/// can say the opposite. As in English, a correction said out loud or a repeat
/// still removes a term.
fn keep_protected(tokens: &[String], labels: &mut [Label], protected: &ProtectedTerms) -> usize {
    let mut restored = 0;
    let mut start = 0;
    while start < labels.len() {
        if labels[start] == Label::Keep {
            start += 1;
            continue;
        }
        let end = labels[start..]
            .iter()
            .position(|label| *label == Label::Keep)
            .map_or(labels.len(), |length| start + length);
        if !corrects(&tokens[start..end]) {
            let after = &tokens[end..tokens.len().min(end + (end - start))];
            let lost = tokens[start..end]
                .iter()
                .filter(|token| protected.contains(token) && !says(after, token))
                .count();
            if lost > 0 {
                labels[start..end].fill(Label::Keep);
                restored += lost;
            }
        }
        start = end;
    }
    restored
}

/// Whether the deleted words say they correct what came before: "perdón",
/// "digo", "mejor", or a "no" with its pause. "pnpm, no npm" has none.
fn corrects(deleted: &[String]) -> bool {
    deleted.iter().enumerate().any(|(at, token)| {
        let word = token.to_lowercase();
        matches!(word.as_str(), "perdón" | "perdon" | "digo" | "mejor")
            || (word == "no" && deleted.get(at + 1).is_some_and(|next| next == ","))
    })
}

fn says(tokens: &[String], word: &str) -> bool {
    let word = word.to_lowercase();
    tokens.iter().any(|token| token.to_lowercase() == word)
}

#[cfg(not(test))]
pub(super) struct Input {
    pub text: String,
}

#[cfg(not(test))]
#[derive(Clone, Copy)]
pub(super) struct TaggerRuntime;

#[cfg(not(test))]
pub(super) enum Model {
    Es(Box<Runtime>),
}

#[cfg(not(test))]
impl super::super::tagger::Runtime for TaggerRuntime {
    type Model = Model;
    type Input = Input;
    type Output = Output;

    fn load(&self) -> Result<Model, Skip> {
        let folder = folder().map_err(|e| Skip::Failed(e.to_string()))?;
        if uses_default_folder() && !is_installed(&folder) {
            super::super::model::start_install_es();
            return Err(Skip::ModelMissing);
        }
        Runtime::load(&folder).map(|runtime| Model::Es(Box::new(runtime)))
    }

    fn run_before(model: &Model, input: &Input, deadline: Instant) -> Result<Output, String> {
        match model {
            Model::Es(runtime) => runtime
                .score_line(&input.text, Some(deadline))
                .map(|labels| Output { labels }),
        }
    }

    fn idle(&self) -> Option<std::time::Duration> {
        crate::labs::unload_idle()
    }
}

#[cfg(not(test))]
pub(super) struct Output {
    pub labels: Vec<Label>,
}

#[cfg(target_os = "macos")]
fn core_ml(model: &super::super::tagger::Loaded, ids: &[i32]) -> Result<Vec<[f32; 4]>, String> {
    use std::ffi::{c_char, c_void};
    unsafe extern "C" {
        fn hex_cleanup_tagger_es_run(
            model: *mut c_void,
            ids: *const i32,
            length: i32,
            logits: *mut f32,
            error: *mut *mut c_char,
        ) -> bool;
    }
    let n = i32::try_from(ids.len()).map_err(|e| e.to_string())?;
    let mut logits = vec![0f32; ids.len() * 4];
    let mut error = std::ptr::null_mut();
    // SAFETY: ids has T integers and logits owns T*4 writable floats; model
    // stays retained while borrowed.
    let ok = unsafe {
        hex_cleanup_tagger_es_run(
            model.as_ptr(),
            ids.as_ptr(),
            n,
            logits.as_mut_ptr(),
            &mut error,
        )
    };
    if !ok {
        return Err(super::super::tagger::take_error(error));
    }
    Ok(logits
        .chunks_exact(4)
        .map(|row| [row[0], row[1], row[2], row[3]])
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_requires_schema_four_and_known_labels() {
        assert!(Config::parse(r#"{"schema_version":4,"max_seq_len":512}"#).is_ok());
        assert!(Config::parse(r#"{"schema_version":3,"max_seq_len":512}"#).is_err());
        assert!(Config::parse(
            r#"{"schema_version":4,"max_seq_len":512,"labels":["KEEP","FILLER","RESTART","CUE"]}"#
        )
        .is_ok());
        assert!(
            Config::parse(r#"{"schema_version":4,"max_seq_len":512,"labels":["KEEP","FILLER"]}"#)
                .is_err()
        );
    }

    #[test]
    fn tokutil_port_matches_python_golden_samples() {
        let golden = r##"{"raw": "La versión tiene que ser la 2.3.1, no, perdón 2.3.0.", "tokens": ["La", "versión", "tiene", "que", "ser", "la", "2.3.1", ",", "no", ",", "perdón", "2.3.0", "."], "labels": ["KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "RESTART", "CUE", "CUE", "CUE", "CUE", "KEEP", "KEEP"], "smooth": ["KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "RESTART", "RESTART", "CUE", "CUE", "CUE", "KEEP", "KEEP"], "safe": ["KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "RESTART", "RESTART", "CUE", "CUE", "CUE", "KEEP", "KEEP"], "cleanup": "La versión tiene que ser la 2.3.0."}
{"raw": "A ver, para el deploy a producción. Primero corré las migraciones con el flag --dry-run, después, eh, después sin el flag. Si la migración tarda más de, de cinco minutos, abortá y hacé rollback a la versión 2.3.1, no, perdón, 2.3.0. Y avisá en el canal de deploys, nada, un mensaje corto alcanza.", "tokens": ["A", "ver", ",", "para", "el", "deploy", "a", "producción", ".", "Primero", "corré", "las", "migraciones", "con", "el", "flag", "--dry-run", ",", "después", ",", "eh", ",", "después", "sin", "el", "flag", ".", "Si", "la", "migración", "tarda", "más", "de", ",", "de", "cinco", "minutos", ",", "abortá", "y", "hacé", "rollback", "a", "la", "versión", "2.3.1", ",", "no", ",", "perdón", ",", "2.3.0", ".", "Y", "avisá", "en", "el", "canal", "de", "deploys", ",", "nada", ",", "un", "mensaje", "corto", "alcanza", "."], "labels": ["RESTART", "FILLER", "RESTART", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "RESTART", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "RESTART", "RESTART", "RESTART", "FILLER", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "RESTART", "RESTART", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "RESTART", "CUE", "CUE", "CUE", "CUE", "CUE", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "CUE", "CUE", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP"], "smooth": ["FILLER", "FILLER", "FILLER", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "RESTART", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "RESTART", "RESTART", "RESTART", "FILLER", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "RESTART", "RESTART", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "RESTART", "RESTART", "CUE", "CUE", "CUE", "CUE", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "CUE", "FILLER", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP"], "safe": ["FILLER", "FILLER", "FILLER", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "RESTART", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "RESTART", "RESTART", "RESTART", "FILLER", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "RESTART", "RESTART", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "RESTART", "RESTART", "CUE", "CUE", "CUE", "CUE", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "CUE", "FILLER", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP", "KEEP"], "cleanup": "Para el deploy a producción Primero corré las migraciones con el flag --dry-run, después sin el flag. Si la migración tarda más de cinco minutos, abortá y hacé rollback a la versión 2.3.0. Y avisá en el canal de deploys, un mensaje corto alcanza."}"##;
        for line in golden.lines() {
            let case: serde_json::Value = serde_json::from_str(line).unwrap();
            let raw = case["raw"].as_str().unwrap();
            let tokens: Vec<String> = serde_json::from_value(case["tokens"].clone()).unwrap();
            let labels: Vec<Label> = serde_json::from_value(case["labels"].clone()).unwrap();
            let smooth: Vec<Label> = serde_json::from_value(case["smooth"].clone()).unwrap();
            let safe: Vec<Label> = serde_json::from_value(case["safe"].clone()).unwrap();
            assert_eq!(tokutil::tokenize(raw), tokens);
            assert_eq!(tokutil::smooth_labels(&tokens, &labels), smooth);
            assert_eq!(tokutil::safe_labels(&tokens, &smooth), safe);
            assert_eq!(
                tokutil::cleanup_text(&tokens, &safe),
                case["cleanup"].as_str().unwrap()
            );
        }
    }

    #[test]
    #[ignore = "needs the installed Spanish cleanup bundle"]
    fn installed_spanish_bundle_scores_a_line() {
        let folder = folder().expect("models dir");
        assert!(
            is_installed(&folder),
            "missing bundle at {}",
            folder.display()
        );
        let _ = uses_default_folder();
        let runtime = Runtime::load(&folder).expect("load Spanish runtime");
        let text = "Eh, che, fijate que el shader tiene, este, un problema.";
        let tokens = tokutil::tokenize(text);
        let labels = runtime.score_line(text, None).expect("score line");
        assert_eq!(labels.len(), tokens.len());
        let (rendered, _, _) = apply(&tokens, &labels, &ProtectedTerms::default());
        assert_eq!(rendered, "Che, fijate que el shader tiene un problema.");
    }

    #[test]
    fn apply_returns_render_and_actions() {
        let text = "Eh, che, fijate que el shader tiene, este, un problema.";
        let tokens = tokutil::tokenize(text);
        let labels: Vec<Label> = tokens
            .iter()
            .map(|token| match token.as_str() {
                "Eh" | "este" => Label::Filler,
                _ => Label::Keep,
            })
            .collect();
        let (rendered, actions, restored) = apply(&tokens, &labels, &ProtectedTerms::default());
        assert_eq!(rendered, "Che, fijate que el shader tiene, un problema.");
        assert_eq!(restored, 0);
        assert!(
            actions
                .iter()
                .any(|a| matches!(a, super::super::decode::Action::DeleteFiller))
        );
    }

    /// Deletes the tokens at `deleted`, with `terms` as the vocabulary.
    fn applied(text: &str, deleted: std::ops::Range<usize>, terms: &[&str]) -> (String, usize) {
        let tokens = tokutil::tokenize(text);
        let labels: Vec<Label> = (0..tokens.len())
            .map(|at| match deleted.contains(&at) {
                true => Label::Restart,
                false => Label::Keep,
            })
            .collect();
        let protected = ProtectedTerms::new(terms.iter().copied());
        let (rendered, _, restored) = apply(&tokens, &labels, &protected);
        (rendered, restored)
    }

    #[test]
    fn a_vocabulary_term_survives_a_deletion_nobody_said() {
        let said = "Usá pnpm, no npm.";
        assert_eq!(applied(said, 1..4, &[]), ("Usá npm.".to_owned(), 0));
        assert_eq!(applied(said, 1..4, &["pnpm"]), (said.to_owned(), 1));
        let said = "Fijate si bun rompe deno.";
        assert_eq!(applied(said, 2..3, &["Bun"]), (said.to_owned(), 1));
    }

    #[test]
    fn a_correction_or_a_repeat_still_removes_a_vocabulary_term() {
        let terms = ["Codex", "webhook"];
        assert_eq!(
            applied("Avisale a Codex, no, perdón, a Claude.", 2..8, &terms),
            ("Avisale a Claude.".to_owned(), 0)
        );
        assert_eq!(
            applied("Quiero que el webhook, el webhook valide.", 2..5, &terms),
            ("Quiero que el webhook valide.".to_owned(), 0)
        );
    }
}
