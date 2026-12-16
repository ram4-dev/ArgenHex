use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Label {
    Keep,
    Filler,
    Restart,
    Cue,
}

fn word_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"(?:https?://[^\s,;]+|[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}|(?:\.{1,2}|~)?/[A-Za-z0-9._~:@()\[\]$-]+(?:/[A-Za-z0-9._~:@()\[\]$-]+)*|[A-Za-z0-9_.()\[\]-]+(?:/[A-Za-z0-9_.()\[\]-]+)+|--?[A-Za-z0-9][A-Za-z0-9_.:-]*(?:=(?:"[^"]*"|'[^']*'|[^\s,;]+))?|[A-Za-z_][A-Za-z0-9_-]*=(?:"[^"]*"|'[^']*'|[^\s,;]+)|[A-Za-zÀ-ÖØ-öø-ÿ0-9_]+:[A-Za-zÀ-ÖØ-öø-ÿ0-9_/-]+|[A-Za-zÀ-ÖØ-öø-ÿ0-9_]+(?:[.'’\-][A-Za-zÀ-ÖØ-öø-ÿ0-9_]+)*|[^\s])"#,
        )
        .expect("word regex")
    })
}

pub fn tokenize(s: &str) -> Vec<String> {
    word_re()
        .find_iter(s)
        .map(|m| m.as_str().to_owned())
        .collect()
}

pub fn detokenize(tokens: &[String]) -> String {
    if tokens.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for (i, t) in tokens.iter().enumerate() {
        if i == 0 {
            out.push_str(t);
        } else if is_no_space_before(t) || is_no_space_after(&tokens[i - 1]) {
            out.push_str(t);
        } else {
            out.push(' ');
            out.push_str(t);
        }
    }
    out.trim().to_owned()
}

fn is_no_space_before(t: &str) -> bool {
    t.chars().count() == 1 && ".,;:?!%)]}>»".contains(t)
}

fn is_no_space_after(t: &str) -> bool {
    t.chars().count() == 1 && "¿¡([{<«".contains(t)
}

fn protected_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r#"^(?:https?://|www\.|/|\./|~/)|^[^@\s]+@[^@\s]+\.[A-Za-z]{2,}$|^--?[A-Za-z0-9]|^[A-Za-z0-9]+(?:\.[A-Za-z0-9]+)+$|^[A-Za-zÀ-ÖØ-öø-ÿ0-9_]+:[A-Za-zÀ-ÖØ-öø-ÿ0-9_/-]+$|[0-9]|[_/\\@#{}\[\]=+*<>|`~^$]"#,
        )
        .expect("protected regex")
    })
}

fn special_char(c: char) -> bool {
    matches!(
        c,
        '_' | '/'
            | '\\'
            | '@'
            | '#'
            | '{'
            | '}'
            | '['
            | ']'
            | '='
            | '+'
            | '*'
            | '<'
            | '>'
            | '|'
            | '`'
            | '~'
            | '^'
            | '$'
    )
}

pub fn is_protected(tok: &str) -> bool {
    if tok.is_empty() {
        return true;
    }
    let low = tok.to_lowercase();
    if low == "http" || low == "https" {
        return true;
    }
    let is_alpha = tok.chars().all(|c| c.is_alphabetic());
    let is_upper = tok.chars().any(|c| c.is_uppercase())
        && tok.chars().all(|c| !c.is_alphabetic() || c.is_uppercase());
    if is_alpha
        && is_upper
        && tok.chars().count() >= 2
        && !in_set(
            &low,
            &["eh", "ah", "mmm", "mm", "emm", "ehm", "ehh", "hm", "hmm"],
        )
    {
        return true;
    }
    protected_re().is_match(tok) || tok.chars().any(special_char)
}

fn in_set(s: &str, set: &[&str]) -> bool {
    set.iter().any(|x| *x == s)
}

fn is_punct_token(tok: &str) -> bool {
    tok.chars().count() == 1 && ".,;:?!¿¡()[]{}\"'«»".contains(tok)
}

fn word_run_len(tokens: &[String], labels: &[Label], i: usize) -> usize {
    let mut count = 1;
    let mut j = i;
    while j > 0 && labels[j - 1] != Label::Keep {
        j -= 1;
        if !is_punct_token(&tokens[j]) {
            count += 1;
        }
    }
    let mut j = i + 1;
    while j < labels.len() && labels[j] != Label::Keep {
        if !is_punct_token(&tokens[j]) {
            count += 1;
        }
        j += 1;
    }
    count
}

fn has_letter(tok: &str) -> bool {
    tok.chars().any(|c| c.is_alphabetic())
}

fn has_alnum(tok: &str) -> bool {
    tok.chars().any(|c| c.is_alphanumeric())
}

fn content_use(tokens: &[String], i: usize) -> bool {
    let low = tokens[i].to_lowercase();
    let prev = if i > 0 {
        tokens[i - 1].to_lowercase()
    } else {
        String::new()
    };
    let nxt = if i + 1 < tokens.len() {
        tokens[i + 1].to_lowercase()
    } else {
        String::new()
    };
    if in_set(&low, &["bueno", "buena", "buenos", "buenas"]) {
        if in_set(
            &prev,
            &[
                "el", "la", "los", "las", "un", "una", "lo", "muy", "mas", "más", "tan", "todo",
                "toda",
            ],
        ) {
            return true;
        }
        if in_set(
            &nxt,
            &[
                "es", "son", "era", "fue", "está", "esta", "están", "estan", "para",
            ],
        ) {
            return true;
        }
    }
    if in_set(&low, &["este", "esta", "estos", "estas"]) {
        if in_set(
            &prev,
            &[
                "", "el", "la", "los", "las", "un", "una", "de", "del", "a", "al", "en", "con",
                "por", "para", "mi", "tu", "su",
            ],
        ) && !nxt.is_empty()
            && !",.;:?!¿¡".contains(&nxt)
            && (!prev.is_empty() || i == 0)
        {
            return true;
        }
    }
    if low == "nada" {
        if in_set(
            &prev,
            &[
                "hay",
                "tengo",
                "tiene",
                "tenés",
                "tenes",
                "encontré",
                "encontre",
                "hacer",
                "de",
                "sin",
            ],
        ) {
            return true;
        }
    }
    if low == "tipo" {
        if nxt == "de"
            && in_set(
                &prev,
                &[
                    "este",
                    "esta",
                    "ese",
                    "esa",
                    "un",
                    "una",
                    "el",
                    "la",
                    "los",
                    "las",
                    "al",
                    "del",
                    "algún",
                    "algun",
                    "cualquier",
                ],
            )
        {
            return true;
        }
        if nxt.chars().next().is_some_and(|c| c.is_numeric()) || number_words(&nxt) {
            return true;
        }
    }
    if low == "viste" {
        if !nxt.is_empty() && !",.;:?!¿¡".contains(&nxt) && !in_set(&prev, &[",", ";", ":"]) {
            return true;
        }
    }
    if low == "digamos" && nxt == "que" {
        return true;
    }
    false
}

fn number_words(low: &str) -> bool {
    in_set(
        low,
        &[
            "un",
            "uno",
            "una",
            "dos",
            "tres",
            "cuatro",
            "cinco",
            "seis",
            "siete",
            "ocho",
            "nueve",
            "diez",
            "once",
            "doce",
            "trece",
            "catorce",
            "quince",
            "dieciséis",
            "dieciseis",
            "diecisiete",
            "dieciocho",
            "diecinueve",
            "veinte",
            "veintiuno",
            "treinta",
            "cuarenta",
            "cincuenta",
            "sesenta",
            "setenta",
            "ochenta",
            "noventa",
            "cien",
            "ciento",
            "mil",
            "millón",
            "millon",
            "millones",
            "medio",
            "media",
        ],
    )
}

fn function_word(low: &str) -> bool {
    in_set(
        low,
        &[
            "el", "la", "los", "las", "un", "una", "unos", "unas", "de", "del", "a", "al", "en",
            "con", "por", "para", "que", "y", "e", "o", "u", "se", "lo", "le", "es", "son", "su",
            "sus", "mi", "tu",
        ],
    )
}

pub fn safe_labels(tokens: &[String], labels: &[Label]) -> Vec<Label> {
    let mut out = labels.to_vec();
    let mut protected = vec![false; tokens.len()];
    for i in 0..tokens.len() {
        if !content_use(tokens, i) {
            continue;
        }
        protected[i] = true;
        let low = tokens[i].to_lowercase();
        if in_set(&low, &["bueno", "buena", "buenos", "buenas"]) && i > 0 {
            let prev = tokens[i - 1].to_lowercase();
            if in_set(
                &prev,
                &[
                    "el", "la", "los", "las", "un", "una", "lo", "muy", "mas", "más", "tan",
                    "todo", "toda",
                ],
            ) {
                protected[i - 1] = true;
            }
        }
        if low == "tipo" && i + 1 < tokens.len() && tokens[i + 1].to_lowercase() == "de" {
            protected[i + 1] = true;
        }
    }
    for i in 0..tokens.len() {
        if protected[i] {
            out[i] = Label::Keep;
        }
    }
    for i in 0..tokens.len() {
        let lab = labels[i];
        if lab == Label::Keep {
            continue;
        }
        let tok = &tokens[i];
        let low = tok.to_lowercase();
        let mut is_exact_repeat = false;
        if i > 0 && tokens[i - 1].to_lowercase() == low {
            is_exact_repeat = true;
        }
        if i + 1 < tokens.len() && tokens[i + 1].to_lowercase() == low {
            is_exact_repeat = true;
        }
        if is_exact_repeat {
            continue;
        }
        let mut run_len = 1;
        let mut j = i;
        while j > 0 && labels[j - 1] != Label::Keep {
            run_len += 1;
            j -= 1;
        }
        let mut j = i + 1;
        while j < labels.len() && labels[j] != Label::Keep {
            run_len += 1;
            j += 1;
        }
        if is_protected(tok) {
            if run_len < 2 {
                out[i] = Label::Keep;
            }
            continue;
        }
        if in_set(
            &low,
            &["no", "ni", "nunca", "jamás", "jamas", "tampoco", "sin"],
        ) && lab != Label::Cue
        {
            let mut near_cue = false;
            for j in [i.wrapping_sub(2), i.wrapping_sub(1), i + 1, i + 2] {
                if j < tokens.len() && labels[j] == Label::Cue {
                    near_cue = true;
                }
            }
            if !near_cue && run_len < 2 {
                out[i] = Label::Keep;
            }
        }
        if function_word(&low) && lab != Label::Cue && word_run_len(tokens, labels, i) < 2 {
            let mut near_same = false;
            for j in [i.wrapping_sub(2), i.wrapping_sub(1), i + 1, i + 2] {
                if j < tokens.len() && j != i && tokens[j].to_lowercase() == low {
                    near_same = true;
                }
            }
            if !near_same {
                out[i] = Label::Keep;
            }
        }
    }
    out
}

const HARD_FILLERS: &[&str] = &["eh", "ehh", "ehm", "emm", "mmm", "mm", "hm", "hmm", "ah"];
const MULTI_FILLERS: &[&[&str]] = &[
    &["o", "sea"],
    &["a", "ver"],
    &["como", "que"],
    &["en", "fin"],
    &["qué", "sé", "yo"],
];
const START_FILLER_PHRASES: &[&[&str]] = &[
    &["bueno", "nada"],
    &["el", "que"],
    &["o", "sea"],
    &["a", "ver"],
    &["en", "fin"],
    &["qué", "sé", "yo"],
    &["eh"],
    &["ah"],
    &["este"],
    &["digamos"],
    &["bueno"],
    &["viste"],
    &["tipo"],
    &["nada"],
    &["mmm"],
    &["mm"],
];

fn slice_eq(lowers: &[String], start: usize, phrase: &[&str]) -> bool {
    if start + phrase.len() > lowers.len() {
        return false;
    }
    lowers[start..start + phrase.len()]
        .iter()
        .zip(phrase)
        .all(|(a, b)| a == b)
}

fn find_repair_span_start(
    tokens: &[String],
    lowers: &[String],
    out: &[Label],
    cue_start: usize,
    target_start: usize,
) -> Option<usize> {
    let n = tokens.len();
    let mut k = cue_start as isize - 1;
    while k >= 0 && ",;:".contains(tokens[k as usize].as_str()) {
        k -= 1;
    }
    if k < 0 {
        return None;
    }
    let k = k as usize;
    let mut clause_start = 0;
    for p in (0..k).rev() {
        if tokens[p] == "." || tokens[p] == "!" || tokens[p] == "?" {
            clause_start = p + 1;
            break;
        }
    }
    let mut tagged_start: Option<usize> = None;
    let mut q = k as isize;
    while q >= clause_start as isize
        && out[q as usize] != Label::Keep
        && !(tokens[q as usize] == "." || tokens[q as usize] == "!" || tokens[q as usize] == "?")
    {
        q -= 1;
    }
    if q < k as isize {
        let mut ts = (q + 1) as usize;
        while ts > clause_start {
            let prev = &lowers[ts - 1];
            if number_words(prev) || prev.chars().next().is_some_and(|c| c.is_numeric()) {
                ts -= 1;
            } else {
                break;
            }
        }
        tagged_start = Some(ts);
    }
    let mut target: Vec<&str> = Vec::new();
    let mut p = target_start;
    while p < n && target.len() < 4 && !(tokens[p] == "." || tokens[p] == "!" || tokens[p] == "?") {
        if !",;:".contains(tokens[p].as_str()) {
            target.push(lowers[p].as_str());
        }
        p += 1;
    }
    let mut anchor: Option<usize> = None;
    if !target.is_empty() {
        let anchor_allowed = [
            "en", "con", "de", "del", "a", "al", "por", "para", "sin", "sobre", "entre", "desde",
            "hasta", "que", "si", "cuando", "porque", "cada", "como", "el", "la", "los", "las",
            "un", "una", "unos", "unas",
        ];
        for l in (1..=4.min(target.len())).rev() {
            let pref = &target[..l];
            if l == 1 && !anchor_allowed.contains(&pref[0]) {
                continue;
            }
            let mut occ: Vec<usize> = Vec::new();
            let mut p = clause_start;
            while p + l <= k + 1 {
                if lowers[p..p + l]
                    .iter()
                    .zip(pref.iter())
                    .all(|(a, b)| a.as_str() == *b)
                {
                    occ.push(p);
                }
                p += 1;
            }
            if let Some(&last) = occ.last() {
                anchor = Some(last);
                if l == 1 {
                    loop {
                        let mut prev_occ: Option<usize> = None;
                        for p2 in clause_start..anchor.unwrap() {
                            if lowers[p2] == pref[0] {
                                prev_occ = Some(p2);
                            }
                        }
                        let Some(po) = prev_occ else { break };
                        let between: Vec<&str> = ((po + 1)..anchor.unwrap())
                            .filter(|&x| !",;:".contains(tokens[x].as_str()))
                            .map(|x| lowers[x].as_str())
                            .collect();
                        if !between.is_empty()
                            && between.iter().all(|b| {
                                in_set(b, HARD_FILLERS)
                                    || in_set(
                                        b,
                                        &[
                                            "este", "ese", "tipo", "nada", "bueno", "digamos", "o",
                                            "sea", "a", "ver",
                                        ],
                                    )
                            })
                        {
                            anchor = Some(po);
                        } else {
                            break;
                        }
                    }
                }
                break;
            }
        }
    }
    match (anchor, tagged_start) {
        (Some(a), Some(t)) => Some(a.min(t)),
        (Some(a), None) => Some(a),
        (None, Some(t)) => Some(t),
        (None, None) => {
            let tk = &tokens[k];
            if !in_set(tk, &[",", ".", "?", "!", "¿", "¡", ";", ":"]) {
                let low = tk.to_lowercase();
                if !in_set(
                    &low,
                    &[
                        "el", "la", "los", "las", "un", "una", "de", "del", "a", "al", "en", "con",
                        "por", "para", "que", "y", "e", "o", "u", "se", "lo", "le", "es", "son",
                        "fue", "era",
                    ],
                ) {
                    return Some(k);
                }
            }
            None
        }
    }
}

fn apply_self_corrections(tokens: &[String], lowers: &[String], out: &mut [Label]) {
    let n = tokens.len();
    let mut i = 0;
    while i < n {
        let low = lowers[i].as_str();
        let mut cue: Option<(usize, usize)> = None;
        if i + 3 < n
            && (tokens[i + 1] == "," || tokens[i + 1] == ";")
            && lowers[i + 2] == "no"
            && has_alnum(&tokens[i])
            && !in_set(
                low,
                &["no", "perdón", "perdon", "mejor", "digo", "o", "sea"],
            )
        {
            let mut handled = false;
            let mut next_i = i;
            let stop = (n.saturating_sub(2)).min(i + 11);
            for k in i + 3..stop {
                if tokens[k] == "." || tokens[k] == "!" || tokens[k] == "?" {
                    break;
                }
                if lowers[k] == low {
                    let mut e = k + 1;
                    if e < n && (tokens[e] == "," || tokens[e] == ";") {
                        e += 1;
                    }
                    if e >= n || lowers[e] != "no" {
                        break;
                    }
                    if !lowers[i + 3..k].iter().any(|x| x == "no") {
                        break;
                    }
                    e += 1;
                    while e < n && in_set(&tokens[e], &[",", ";", ":"]) {
                        e += 1;
                    }
                    if e < n && has_alnum(&tokens[e]) {
                        for q in i..e {
                            out[q] = if lowers[q] == "no" || in_set(&tokens[q], &[",", ";", ":"]) {
                                Label::Cue
                            } else {
                                Label::Restart
                            };
                        }
                        next_i = e;
                        handled = true;
                    }
                    break;
                }
            }
            if handled {
                i = next_i;
                continue;
            }
        }
        if low == "o" && i + 2 < n && lowers[i + 1] == "sea" && lowers[i + 2] == "no" {
            cue = Some((i, i + 3));
        } else if low == "no" {
            let mut j = i + 1;
            while j < n && in_set(&tokens[j], &[",", ";", ":"]) {
                j += 1;
            }
            if j < n && in_set(&lowers[j], &["mejor", "perdón", "perdon", "digo"]) {
                cue = Some((i, j + 1));
            }
        } else if in_set(low, &["perdón", "perdon", "digo"])
            && i > 0
            && in_set(&tokens[i - 1], &[",", ";", ":"])
        {
            if i + 1 < n && in_set(&tokens[i + 1], &[",", ";", ":"]) {
                cue = Some((i, i + 1));
            }
        }
        let Some((cue_start, mut cue_end)) = cue else {
            i += 1;
            continue;
        };
        while cue_end < n && in_set(&tokens[cue_end], &[",", ";", ":"]) {
            cue_end += 1;
        }
        let mut target_start = cue_end;
        while target_start < n && in_set(&tokens[target_start], &["¿", "¡", "\"", "«"]) {
            target_start += 1;
        }
        if target_start >= n || !has_alnum(&tokens[target_start]) {
            i = (i + 1).max(cue_end);
            continue;
        }
        if let Some(span_start) =
            find_repair_span_start(tokens, lowers, out, cue_start, target_start)
        {
            if span_start < cue_start {
                for k in cue_start..cue_end {
                    out[k] = Label::Cue;
                }
                for k in span_start..cue_start {
                    out[k] = Label::Restart;
                }
            }
        }
        if target_start < n && lowers[target_start] == "no" {
            out[target_start] = Label::Keep;
        }
        i = (i + 1).max(cue_end);
    }
}

fn apply_cross_period_repairs(tokens: &[String], lowers: &[String], out: &mut [Label]) {
    let n = tokens.len();
    if n < 4 {
        return;
    }
    for b in 1..n - 3 {
        if !(tokens[b] == "." || tokens[b] == "!" || tokens[b] == "?") {
            continue;
        }
        let prev_end = b - 1;
        let ns = b + 1;
        let mut match_len = 0;
        let max_len = 4.min(prev_end + 1).min(n - ns);
        for l in (1..=max_len).rev() {
            let seg_prev = &tokens[prev_end + 1 - l..b];
            let seg_next = &tokens[ns..ns + l];
            let bad = seg_prev
                .iter()
                .chain(seg_next.iter())
                .any(|t| t.chars().count() == 1 && ",;:¿¡\"'()[]".contains(t));
            if bad {
                continue;
            }
            if seg_prev
                .iter()
                .map(|t| t.to_lowercase())
                .eq(seg_next.iter().map(|t| t.to_lowercase()))
            {
                match_len = l;
                break;
            }
        }
        if match_len == 0 {
            continue;
        }
        let after = ns + match_len;
        if after >= n || !in_set(&lowers[after], &["no", "perdón", "perdon", "digo"]) {
            continue;
        }
        let mut cue_end = after + 1;
        if cue_end >= n || in_set(&tokens[cue_end], &[".", "!", "?"]) {
            continue;
        }
        if !in_set(&tokens[cue_end], &[",", ";", ":"]) {
            continue;
        }
        while cue_end < n && in_set(&tokens[cue_end], &[",", ";", ":"]) {
            cue_end += 1;
        }
        let tstart = cue_end;
        if tstart >= n || !has_alnum(&tokens[tstart]) {
            continue;
        }
        let mut start = prev_end + 1 - match_len;
        if start > 0
            && lowers[start - 1] == lowers[tstart]
            && !in_set(&tokens[start - 1], &[".", "!", "?"])
        {
            start -= 1;
        }
        for k in start..=b {
            out[k] = Label::Restart;
        }
        for k in ns..after {
            out[k] = Label::Restart;
        }
        for k in after..cue_end {
            out[k] = Label::Cue;
        }
    }
}

pub fn smooth_labels(tokens: &[String], labels: &[Label]) -> Vec<Label> {
    let mut out = labels.to_vec();
    let lowers: Vec<String> = tokens.iter().map(|t| t.to_lowercase()).collect();
    let mut starts = vec![0usize];
    for (i, t) in tokens.iter().enumerate() {
        if t == "." || t == "?" || t == "!" {
            starts.push(i + 1);
        }
    }
    for &s in &starts {
        let mut i = s;
        while i < tokens.len() && in_set(&tokens[i], &["¿", "¡", "\"", "«", "'"]) {
            i += 1;
        }
        while i < tokens.len() {
            let mut matched = false;
            for phrase in START_FILLER_PHRASES {
                let l = phrase.len();
                if slice_eq(&lowers, i, phrase) {
                    let j = i + l;
                    if j < tokens.len() && in_set(&tokens[j], &[",", ".", ";", ":"]) {
                        for k in i..=j {
                            out[k] = Label::Filler;
                        }
                        i = j + 1;
                        matched = true;
                        break;
                    }
                }
            }
            if !matched {
                break;
            }
        }
    }
    for &s in &starts {
        let mut i = s;
        while i < tokens.len() && in_set(&tokens[i], &["¿", "¡", "\"", "«", "'"]) {
            i += 1;
        }
        if i + 1 < tokens.len()
            && lowers[i] == "tipo"
            && in_set(
                &lowers[i + 1],
                &[
                    "el", "la", "los", "las", "un", "una", "este", "esta", "ese", "esa", "mi",
                    "tu", "su", "hay",
                ],
            )
        {
            out[i] = Label::Filler;
        }
    }
    for i in 0..tokens.len() {
        let lab = out[i];
        let low = lowers[i].as_str();
        if lab == Label::Keep && in_set(low, HARD_FILLERS) {
            let mut neighbors: Vec<&String> = Vec::new();
            if i > 0 {
                neighbors.push(&tokens[i - 1]);
            }
            if i + 1 < tokens.len() {
                neighbors.push(&tokens[i + 1]);
            }
            if !neighbors
                .iter()
                .any(|n| n.chars().any(|ch| ch.is_numeric()) && n.as_str() != ".")
            {
                out[i] = Label::Filler;
            }
        }
    }
    for phrase in MULTI_FILLERS {
        let l = phrase.len();
        if tokens.len() < l {
            continue;
        }
        for i in 0..=tokens.len() - l {
            if slice_eq(&lowers, i, phrase) {
                let has_del = out[i..i + l].iter().any(|x| *x != Label::Keep);
                if has_del {
                    for j in i..i + l {
                        if out[j] == Label::Keep {
                            out[j] = Label::Filler;
                        }
                    }
                }
            }
        }
    }
    for i in 0..tokens.len() {
        if out[i] == Label::Keep && lowers[i] == "tipo" && i > 0 && out[i - 1] != Label::Keep {
            out[i] = Label::Filler;
        }
    }
    let comma_wrapped = [
        "tipo", "nada", "digamos", "viste", "este", "eh", "ehh", "ehm", "emm", "mmm", "mm",
        "bueno", "ah",
    ];
    for i in 0..tokens.len() {
        let low = lowers[i].as_str();
        if comma_wrapped.contains(&low) && i > 0 && i + 1 < tokens.len() {
            if in_set(&tokens[i - 1], &[",", ";"]) && in_set(&tokens[i + 1], &[",", ";"]) {
                out[i] = Label::Filler;
            }
        }
        if low == "o" && i + 1 < tokens.len() && lowers[i + 1] == "sea" {
            let prev_ok = i > 0 && in_set(&tokens[i - 1], &[",", ";"]);
            let next_ok = i + 2 < tokens.len() && in_set(&tokens[i + 2], &[",", ";"]);
            if prev_ok && next_ok {
                out[i] = Label::Filler;
                out[i + 1] = Label::Filler;
            }
        }
    }
    for i in 0..tokens.len() {
        let low = lowers[i].as_str();
        if low != "bueno" || i + 1 >= tokens.len() || !in_set(&tokens[i + 1], &[",", ";"]) {
            continue;
        }
        let prev = if i > 0 { lowers[i - 1].as_str() } else { "" };
        if in_set(
            prev,
            &[
                "entonces", "pero", "y", "que", "ahora", "después", "despues", "luego", "así",
                "asi", "nada",
            ],
        ) {
            out[i] = Label::Filler;
            out[i + 1] = Label::Filler;
        }
    }
    if tokens.len() >= 3 {
        for i in 0..=tokens.len() - 3 {
            if in_set(
                &lowers[i],
                &[
                    "no", "que", "el", "la", "los", "las", "un", "una", "de", "del", "a", "al",
                    "en", "con", "por", "para", "y", "e", "o", "u", "se", "lo", "le", "es", "son",
                ],
            ) && in_set(&tokens[i + 1], &[",", ";"])
                && lowers[i + 2] == lowers[i]
                && out[i + 2] == Label::Keep
            {
                out[i] = Label::Restart;
                out[i + 1] = Label::Restart;
            }
        }
    }
    if tokens.len() >= 4 {
        for i in 1..tokens.len() - 2 {
            if lowers[i] == "este"
                && out[i] == Label::Keep
                && in_set(&lowers[i + 1], &["y", "e", "o"])
                && in_set(
                    &lowers[i + 2],
                    &[
                        "quiero", "tiene", "tienen", "puede", "pueden", "es", "son", "hay", "va",
                        "van", "está", "esta", "están", "estan", "hace", "hacen", "queda",
                        "necesito", "debe", "deben",
                    ],
                )
            {
                out[i] = Label::Filler;
            }
        }
    }
    for i in 0..tokens.len() {
        if lowers[i] != "viste" || out[i] != Label::Keep {
            continue;
        }
        let nxt = if i + 1 < tokens.len() {
            tokens[i + 1].as_str()
        } else {
            ""
        };
        if !in_set(nxt, &["", ".", "?", "!", "...", "…"]) {
            continue;
        }
        let mut has_word = false;
        let mut j = i;
        while j > 0 {
            j -= 1;
            if tokens[j] == "." || tokens[j] == "!" || tokens[j] == "?" {
                break;
            }
            if has_letter(&tokens[j]) {
                has_word = true;
                break;
            }
        }
        if has_word {
            out[i] = Label::Filler;
        }
    }
    if tokens.len() >= 3 {
        for i in 0..=tokens.len() - 3 {
            if lowers[i] == "nada" && in_set(&tokens[i + 1], &[",", ";"]) && lowers[i + 2] == "eso"
            {
                out[i] = Label::Filler;
                out[i + 1] = Label::Filler;
                out[i + 2] = Label::Filler;
            }
        }
    }
    for i in 2..tokens.len() {
        if in_set(&tokens[i - 1], &[".", "!", "?"])
            && lowers[i] == lowers[i - 2]
            && in_set(
                &lowers[i],
                &[
                    "no", "que", "el", "la", "los", "las", "de", "del", "a", "al", "en", "con",
                    "por", "para", "y",
                ],
            )
            && out[i] == Label::Keep
            && out[i - 2] == Label::Keep
        {
            out[i - 1] = Label::Restart;
            out[i] = Label::Restart;
        }
    }
    apply_self_corrections(tokens, &lowers, &mut out);
    apply_cross_period_repairs(tokens, &lowers, &mut out);
    let preps = ["con", "en", "de", "sin", "por", "para", "a"];
    if tokens.len() >= 4 {
        for i in 1..tokens.len() - 2 {
            if out[i] == Label::Keep || !has_letter(&tokens[i]) {
                continue;
            }
            if !preps.contains(&lowers[i - 1].as_str()) {
                continue;
            }
            if lowers[i + 1] == "no" && preps.contains(&lowers[i + 2].as_str()) {
                out[i] = Label::Keep;
                continue;
            }
            let stop = (tokens.len() - 1).min(i + 6);
            for j in i + 1..stop {
                if lowers[j] == "no" && preps.contains(&lowers[j + 1].as_str()) {
                    if (i + 1..j).any(|x| lowers[x] == lowers[i]) {
                        out[i] = Label::Keep;
                    }
                    break;
                }
            }
        }
    }
    for i in 0..tokens.len() {
        if out[i] != Label::Keep || !has_letter(&tokens[i]) {
            continue;
        }
        let mut j = i + 1;
        let mut nonpunct_deleted = false;
        while j < tokens.len()
            && !(tokens[j] == "." || tokens[j] == "!" || tokens[j] == "?")
            && out[j] != Label::Keep
        {
            if !",;:¿¡\"'()[]".contains(tokens[j].as_str()) {
                nonpunct_deleted = true;
            }
            j += 1;
        }
        if j < tokens.len()
            && j > i + 1
            && j - i <= 5
            && out[j] == Label::Keep
            && lowers[j] == lowers[i]
            && !in_set(&tokens[j], &[",", ";", ":", "?", "!"])
            && nonpunct_deleted
        {
            out[i] = Label::Restart;
        }
    }
    if tokens.len() >= 5 {
        for i in 0..=tokens.len() - 5 {
            if in_set(&tokens[i + 1], &[".", "!", "?"])
                && lowers[i] == lowers[i + 2]
                && in_set(&lowers[i + 3], &["no", "perdón", "perdon"])
            {
                out[i] = Label::Restart;
                out[i + 1] = Label::Restart;
                out[i + 2] = Label::Restart;
                out[i + 3] = Label::Cue;
                if i + 4 < tokens.len() && in_set(&tokens[i + 4], &[",", ".", ";"]) {
                    out[i + 4] = Label::Cue;
                }
            }
        }
    }
    out
}

fn is_punct(t: &str) -> bool {
    t.chars().count() == 1 && ".,;:?!".contains(t)
}

fn collapse_space_before_punct(s: &str) -> String {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\s+([,.;:?!%)])").expect("punct spacing"));
    let mut out = String::new();
    let mut last = 0;
    for caps in re.captures_iter(s) {
        let Some(m) = caps.get(0) else { continue };
        let after = s[m.end()..].chars().next();
        if after.is_some_and(|c| c == '/' || c.is_alphanumeric() || c == '_') {
            continue;
        }
        out.push_str(&s[last..m.start()]);
        out.push_str(caps.get(1).unwrap().as_str());
        last = m.end();
    }
    out.push_str(&s[last..]);
    out
}

fn strip_empty_spanish(s: &str, ch: char) -> String {
    let re = Regex::new(&format!("{}\\s*", regex::escape(&ch.to_string()))).unwrap();
    let mut out = String::new();
    let mut last = 0;
    for m in re.find_iter(s) {
        let after = s[m.end()..].chars().next();
        if after.is_none() || after.is_some_and(|c| ",.;:!?".contains(c)) {
            out.push_str(&s[last..m.start()]);
            last = m.end();
        }
    }
    out.push_str(&s[last..]);
    out
}

fn split_sentences(s: &str) -> Vec<String> {
    let re = Regex::new(r"[.!?]\s+").unwrap();
    let mut out = Vec::new();
    let mut last = 0;
    for m in re.find_iter(s) {
        let punct_end = m.start() + 1;
        out.push(s[last..punct_end].to_owned());
        last = m.end();
    }
    out.push(s[last..].to_owned());
    out
}

fn add_spanish_opener(seg: &str, mark: char) -> String {
    let quote_prefix: Vec<char> = "\"«'".chars().collect();
    let mut chars = seg.char_indices();
    let mut idx = 0;
    let mut prefix_end = 0;
    let mut prefix = String::new();
    for (at, c) in chars.by_ref() {
        if quote_prefix.contains(&c) {
            prefix.push(c);
            idx = at + c.len_utf8();
            prefix_end = idx;
        } else {
            idx = at;
            prefix_end = at;
            break;
        }
    }
    let _ = idx;
    if prefix_end > seg.len() {
        return seg.to_owned();
    }
    let rest = &seg[prefix_end..];
    let first = rest.chars().next();
    if first.is_some_and(|c| c.is_alphabetic()) {
        format!("{prefix}{mark}{rest}")
    } else {
        seg.to_owned()
    }
}

pub fn cleanup_text(tokens: &[String], labels: &[Label]) -> String {
    let mut kept: Vec<(String, usize)> = tokens
        .iter()
        .enumerate()
        .filter(|(i, _)| labels[*i] == Label::Keep)
        .map(|(i, t)| (t.clone(), i))
        .collect();
    if kept.is_empty() {
        return String::new();
    }
    while !kept.is_empty() && is_punct(&kept[0].0) {
        kept.remove(0);
    }
    let mut cleaned: Vec<(String, usize)> = Vec::new();
    for (t, idx) in kept {
        if is_punct(&t) && !cleaned.is_empty() {
            let prev = cleaned.last().unwrap().0.clone();
            if is_punct(&prev) {
                if t == "." && prev == "." {
                    if cleaned.len() >= 2 && cleaned[cleaned.len() - 2].0 == "." {
                        continue;
                    }
                } else if t == "?" || t == "!" {
                    while !cleaned.is_empty()
                        && is_punct(&cleaned.last().unwrap().0)
                        && cleaned.last().unwrap().0 != t
                    {
                        cleaned.pop();
                    }
                    if !cleaned.is_empty() && cleaned.last().unwrap().0 == t {
                        continue;
                    }
                } else if in_set(&prev, &[",", ";", ":"]) && in_set(&t, &[".", "!", "?"]) {
                    *cleaned.last_mut().unwrap() = (t, idx);
                    continue;
                } else {
                    continue;
                }
            }
            if in_set(&t, &[",", ";", ":"]) && "¿¡([{".contains(&prev) {
                continue;
            }
        }
        cleaned.push((t, idx));
    }
    let mut out: Vec<(String, usize)> = Vec::new();
    for (j, (t, idx)) in cleaned.iter().enumerate() {
        if in_set(t, &[",", ";", ":"]) && j + 1 < cleaned.len() && ")]}".contains(&cleaned[j + 1].0)
        {
            continue;
        }
        if t == "," && j + 1 == cleaned.len() {
            continue;
        }
        out.push((t.clone(), *idx));
    }
    let continuation_caps = [
        "de", "del", "a", "al", "en", "con", "por", "para", "que", "es", "son", "está", "esta",
        "están", "estan", "hay", "tiene", "tienen",
    ];
    let dangling = [
        "a", "al", "de", "del", "en", "con", "por", "para", "sin", "el", "la", "los", "las", "un",
        "una", "unos", "unas", "que", "y", "e", "o", "u", "ni", "pero", "sino", "porque", "cuando",
        "si", "mientras", "aunque",
    ];
    let unit_words = [
        "segundo",
        "segundos",
        "milisegundo",
        "milisegundos",
        "minuto",
        "minutos",
        "hora",
        "horas",
        "ms",
        "kb",
        "mb",
        "gb",
        "tb",
        "millón",
        "millon",
        "millones",
        "peso",
        "pesos",
        "dólar",
        "dolar",
        "dólares",
        "dolares",
        "usd",
        "eur",
        "ciento",
    ];
    let mut fixed: Vec<(String, usize)> = Vec::new();
    let mut i = 0;
    while i < out.len() {
        let (mut t, idx) = out[i].clone();
        let mut merged = false;
        if t == "." && !fixed.is_empty() && i + 1 < out.len() {
            let (prev, prev_idx) = fixed.last().unwrap().clone();
            let (nxt, nxt_idx) = out[i + 1].clone();
            let adjacent = prev_idx + 1 == idx;
            let low_next = nxt.to_lowercase();
            let prev_low = prev.to_lowercase();
            let has_digit = prev.chars().any(|ch| ch.is_numeric());
            let is_caps = prev.chars().count() >= 2
                && prev.chars().all(|ch| ch.is_alphabetic())
                && prev.chars().any(|ch| ch.is_uppercase())
                && prev
                    .chars()
                    .all(|ch| !ch.is_alphabetic() || ch.is_uppercase());
            let mut should_merge = false;
            if adjacent && has_digit && in_set(&low_next, &continuation_caps) {
                should_merge = true;
            } else if adjacent && is_caps && in_set(&low_next, &continuation_caps) {
                should_merge = true;
            } else if adjacent && has_letter(&prev) && in_set(&prev_low, &dangling) {
                should_merge = true;
            } else if adjacent
                && in_set(&prev_low, &unit_words)
                && (in_set(&low_next, &continuation_caps)
                    || in_set(&low_next, &["es", "son", "hay", "tiene", "tienen"]))
            {
                should_merge = true;
            }
            if should_merge {
                if nxt.chars().next().is_some_and(|c| c.is_uppercase()) {
                    let mut chars = nxt.chars();
                    let first = chars.next().unwrap().to_lowercase().collect::<String>();
                    let rest: String = chars.collect();
                    t = format!("{first}{rest}");
                } else {
                    t = nxt;
                }
                fixed.push((t, nxt_idx));
                i += 2;
                merged = true;
            }
        }
        if !merged {
            fixed.push(out[i].clone());
            i += 1;
        }
    }
    out = fixed;
    let text_tokens: Vec<String> = out.iter().map(|(t, _)| t.clone()).collect();
    let mut s = detokenize(&text_tokens);
    s = collapse_space_before_punct(&s);
    s = Regex::new(r"([¿¡(\[])\s+")
        .unwrap()
        .replace_all(&s, "$1")
        .into_owned();
    s = Regex::new(r",\s*,+")
        .unwrap()
        .replace_all(&s, ",")
        .into_owned();
    s = Regex::new(r",\s*([.;:?!])")
        .unwrap()
        .replace_all(&s, "$1")
        .into_owned();
    s = Regex::new(r"([;:])\s*,+")
        .unwrap()
        .replace_all(&s, "$1")
        .into_owned();
    s = Regex::new(r"\.{2,}")
        .unwrap()
        .replace_all(&s, |caps: &regex::Captures| {
            if caps.get(0).unwrap().as_str().len() >= 4 {
                "...".to_owned()
            } else {
                ".".to_owned()
            }
        })
        .into_owned();
    s = Regex::new(r"^[,;:.?!]+\s*")
        .unwrap()
        .replace_all(&s, "")
        .into_owned();
    s = Regex::new(r"¿\s*\?")
        .unwrap()
        .replace_all(&s, "")
        .into_owned();
    s = Regex::new(r"¡\s*!")
        .unwrap()
        .replace_all(&s, "")
        .into_owned();
    s = strip_empty_spanish(&s, '¿');
    s = strip_empty_spanish(&s, '¡');
    s = collapse_space_before_punct(&s);
    s = Regex::new(r",\s*([.;:?!])")
        .unwrap()
        .replace_all(&s, "$1")
        .into_owned();
    s = Regex::new(r"^[,;:.?!]+\s*")
        .unwrap()
        .replace_all(&s, "")
        .into_owned();
    s = Regex::new(r"[,;:\s]+$")
        .unwrap()
        .replace_all(&s, "")
        .into_owned();
    s = Regex::new(r"\s+")
        .unwrap()
        .replace_all(&s, " ")
        .into_owned();
    s = s.trim().to_owned();
    s = Regex::new(r#"(^|[.!?]\s+)([¿¡"«']*)([a-záéíóúüñ])"#)
        .unwrap()
        .replace_all(&s, |caps: &regex::Captures| {
            let mut third = caps.get(3).unwrap().as_str().chars();
            let first = third.next().unwrap();
            let upper: String = first.to_uppercase().collect();
            let rest: String = third.collect();
            format!("{}{}{}{}", &caps[1], &caps[2], upper, rest)
        })
        .into_owned();
    let sentences = split_sentences(&s);
    let mut fixed_sentences = Vec::new();
    for mut seg in sentences {
        if seg.ends_with('?') && !seg.contains('¿') {
            seg = add_spanish_opener(&seg, '¿');
        } else if seg.ends_with('!') && !seg.contains('¡') {
            seg = add_spanish_opener(&seg, '¡');
        }
        fixed_sentences.push(seg);
    }
    s = fixed_sentences.join(" ");
    if let Some(last) = s.chars().last() {
        if last.is_alphanumeric() || last == ')' {
            s.push('.');
        }
    }
    s
}
