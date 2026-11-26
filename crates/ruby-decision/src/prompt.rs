use serde::{Deserialize, Serialize};
use tokenizers::Tokenizer;

pub const MAX_LEN: usize = 1024;
pub const HEAD_MAX_LEN: usize = 256;
pub const PAD_ID: i64 = 0;
pub const CLS_ID: i64 = 1;
pub const SEP_ID: i64 = 1;
pub const MASK_ID: i64 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuestionType {
    Choice = 0,
    Score = 1,
    Noul = 2,
}

impl QuestionType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Choice => "choice",
            Self::Score => "score",
            Self::Noul => "noul",
        }
    }
}

#[derive(Debug, Clone)]
pub struct LayaQuestion {
    pub qtype: QuestionType,
    pub instructions: String,
    pub options: Vec<(String, String)>,
}

impl LayaQuestion {
    pub fn noul(instructions: impl Into<String>) -> Self {
        Self {
            qtype: QuestionType::Noul,
            instructions: instructions.into(),
            options: vec![
                ("false".into(), "false: no, the statement does not hold".into()),
                ("true".into(), "true: yes, the statement holds".into()),
            ],
        }
    }

    pub fn score(instructions: impl Into<String>, rubric: &[&str]) -> Self {
        let options = rubric
            .iter()
            .enumerate()
            .map(|(i, desc)| (i.to_string(), format!("level {i}: {desc}")))
            .collect();
        Self {
            qtype: QuestionType::Score,
            instructions: instructions.into(),
            options,
        }
    }

    pub fn choice(instructions: impl Into<String>, criteria: &[(&str, &str)]) -> Self {
        let options = criteria
            .iter()
            .map(|(k, desc)| {
                let text = if desc.is_empty() {
                    (*k).to_string()
                } else {
                    format!("{k}: {desc}")
                };
                ((*k).to_string(), text)
            })
            .collect();
        Self {
            qtype: QuestionType::Choice,
            instructions: instructions.into(),
            options,
        }
    }
}

#[derive(Debug, Clone)]
pub struct EncodedItem {
    pub input_ids: Vec<i64>,
    pub marker_pos: Vec<i64>,
    pub labels: Vec<String>,
    pub qtype: i64,
}

#[derive(Debug, Clone)]
pub struct EncodedBatch {
    pub batch_size: usize,
    pub seq_len: usize,
    pub num_markers: usize,
    pub input_ids: Vec<i64>,
    pub attention_mask: Vec<i64>,
    pub marker_pos: Vec<i64>,
    pub marker_mask: Vec<bool>,
    pub qtype: Vec<i64>,
    pub active_counts: Vec<usize>,
    pub labels_per_item: Vec<Vec<String>>,
}

pub fn encode_question(
    tokenizer: &Tokenizer,
    state: &str,
    question: &LayaQuestion,
) -> anyhow::Result<EncodedItem> {
    let head_text = format!("{} question: {}", question.qtype.as_str(), question.instructions);
    let head_enc = tokenizer
        .encode(head_text, false)
        .map_err(|e| anyhow::anyhow!("tokenizer encode head error: {e}"))?;
    let head_ids: Vec<i64> = head_enc.get_ids().iter().map(|&id| id as i64).collect();

    let mut option_ids: Vec<Vec<i64>> = Vec::with_capacity(question.options.len());
    for (_, opt_text) in &question.options {
        let enc = tokenizer
            .encode(format!(" {opt_text}"), false)
            .map_err(|e| anyhow::anyhow!("tokenizer encode option error: {e}"))?;
        let mut seq = Vec::with_capacity(49);
        seq.push(MASK_ID);
        seq.extend(enc.get_ids().iter().take(48).map(|&id| id as i64));
        option_ids.push(seq);
    }

    let opt_total: usize = option_ids.iter().map(|v| v.len()).sum();
    let mut option_budget = HEAD_MAX_LEN as isize - opt_total as isize;
    if option_budget < 16 && !option_ids.is_empty() {
        let each = ((HEAD_MAX_LEN - 16) / option_ids.len()).max(4);
        for v in &mut option_ids {
            v.truncate(each);
        }
        let new_total: usize = option_ids.iter().map(|v| v.len()).sum();
        option_budget = HEAD_MAX_LEN as isize - new_total as isize;
    }

    let head_take = (option_budget.max(8) as usize).min(head_ids.len());
    let mut ids = Vec::with_capacity(256);
    ids.push(CLS_ID);
    ids.extend_from_slice(&head_ids[..head_take]);
    ids.push(SEP_ID);

    let mut markers = Vec::with_capacity(option_ids.len());
    for opt in &option_ids {
        markers.push(ids.len() as i64);
        ids.extend_from_slice(opt);
    }
    ids.push(SEP_ID);

    let state_enc = tokenizer
        .encode(state, false)
        .map_err(|e| anyhow::anyhow!("tokenizer encode state error: {e}"))?;
    let rem = MAX_LEN.saturating_sub(ids.len() + 1);
    ids.extend(state_enc.get_ids().iter().take(rem).map(|&id| id as i64));
    ids.push(SEP_ID);
    ids.truncate(MAX_LEN);

    let labels = question.options.iter().map(|(k, _)| k.clone()).collect();
    Ok(EncodedItem {
        input_ids: ids,
        marker_pos: markers,
        labels,
        qtype: question.qtype as i64,
    })
}

pub fn pack_batch(items: &[EncodedItem]) -> EncodedBatch {
    let batch_size = items.len();
    let seq_len = items.iter().map(|i| i.input_ids.len()).max().unwrap_or(1).max(1);
    let num_markers = items.iter().map(|i| i.marker_pos.len()).max().unwrap_or(1).max(1);

    let mut input_ids = vec![PAD_ID; batch_size * seq_len];
    let mut attention_mask = vec![0i64; batch_size * seq_len];
    let mut marker_pos = vec![0i64; batch_size * num_markers];
    let mut marker_mask = vec![false; batch_size * num_markers];
    let mut qtype = Vec::with_capacity(batch_size);
    let mut active_counts = Vec::with_capacity(batch_size);
    let mut labels_per_item = Vec::with_capacity(batch_size);

    for (b, item) in items.iter().enumerate() {
        let s_off = b * seq_len;
        for (j, &tok) in item.input_ids.iter().enumerate() {
            input_ids[s_off + j] = tok;
            attention_mask[s_off + j] = 1;
        }
        let m_off = b * num_markers;
        for (j, &pos) in item.marker_pos.iter().enumerate() {
            marker_pos[m_off + j] = pos;
            marker_mask[m_off + j] = true;
        }
        qtype.push(item.qtype);
        active_counts.push(item.marker_pos.len());
        labels_per_item.push(item.labels.clone());
    }

    EncodedBatch {
        batch_size,
        seq_len,
        num_markers,
        input_ids,
        attention_mask,
        marker_pos,
        marker_mask,
        qtype,
        active_counts,
        labels_per_item,
    }
}

pub fn softmax(logits: &[f32], temperature: f32) -> Vec<f32> {
    if logits.is_empty() {
        return Vec::new();
    }
    let t = if temperature > 0.0 { temperature } else { 1.0 };
    let scaled: Vec<f32> = logits.iter().map(|&x| x / t).collect();
    let max = scaled.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let exps: Vec<f32> = scaled.iter().map(|&x| (x - max).exp()).collect();
    let sum: f32 = exps.iter().sum();
    if sum <= 0.0 {
        vec![1.0 / logits.len() as f32; logits.len()]
    } else {
        exps.into_iter().map(|e| e / sum).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_softmax_invariants() {
        let probs = softmax(&[1.0, 2.0, -1.0], 1.0);
        let sum: f32 = probs.iter().sum();
        assert!((sum - 1.0).abs() < 1e-5);
        assert!(probs[1] > probs[0] && probs[0] > probs[2]);
    }

    #[test]
    fn test_pack_batch_shapes_and_masks() {
        let a = EncodedItem {
            input_ids: vec![CLS_ID, 10, SEP_ID, MASK_ID, 20, SEP_ID, 30, SEP_ID],
            marker_pos: vec![3],
            labels: vec!["a".into()],
            qtype: 2,
        };
        let b = EncodedItem {
            input_ids: vec![CLS_ID, 11, SEP_ID, MASK_ID, 21, MASK_ID, 22, SEP_ID, 31, 32, SEP_ID],
            marker_pos: vec![3, 5],
            labels: vec!["false".into(), "true".into()],
            qtype: 0,
        };
        let packed = pack_batch(&[a, b]);
        assert_eq!(packed.batch_size, 2);
        assert_eq!(packed.seq_len, 11);
        assert_eq!(packed.num_markers, 2);
        assert_eq!(packed.input_ids.len(), 22);
        assert_eq!(packed.attention_mask[7], 1);
        assert_eq!(packed.attention_mask[8], 0);
        assert_eq!(packed.marker_mask, vec![true, false, true, true]);
    }
}
