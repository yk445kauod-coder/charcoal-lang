//! Arabic text normalization shared by tokenizer training and inference.

use tokenizers::NormalizerWrapper;
use tokenizers::normalizers::replace::ReplacePattern;
use tokenizers::normalizers::unicode::NFKC;
use tokenizers::normalizers::{Replace, Sequence};
use unicode_normalization::UnicodeNormalization;

use crate::{AiError, Result};

#[derive(Clone, Debug, Default)]
pub struct TokenizerOptions {
    pub arabic_normalization: bool,
}

pub fn normalize_arabic(text: &str) -> String {
    let decomposed: String = text.nfkc().collect();
    let mut normalized = String::with_capacity(decomposed.len());
    for character in decomposed.chars() {
        if is_arabic_diacritic(character) || character == '\u{0640}' || is_bidi_control(character) {
            continue;
        }
        normalized.push(match character {
            '\u{0622}' | '\u{0623}' | '\u{0625}' | '\u{0671}' => '\u{0627}',
            '\u{0660}'..='\u{0669}' => char::from(b'0' + (character as u32 - 0x0660) as u8),
            '\u{06F0}'..='\u{06F9}' => char::from(b'0' + (character as u32 - 0x06F0) as u8),
            other => other,
        });
    }
    normalized
}

pub(crate) fn normalizers(options: &TokenizerOptions) -> Result<Option<NormalizerWrapper>> {
    if !options.arabic_normalization {
        return Ok(None);
    }
    let mut sequence = vec![
        NormalizerWrapper::NFKC(NFKC),
        replace(
            r"[\u{0610}-\u{061A}\u{064B}-\u{065F}\u{0670}\u{06D6}-\u{06DC}\u{06DF}-\u{06E4}\u{06E7}-\u{06E8}\u{06EA}-\u{06ED}]",
            "",
        )?,
        replace(r"\u{0640}", "")?,
        replace(r"[\u{200E}\u{200F}\u{202A}-\u{202E}\u{2066}-\u{2069}]", "")?,
        replace(r"[\u{0622}\u{0623}\u{0625}\u{0671}]", "\u{0627}")?,
    ];
    for (from, to) in [
        ('\u{0660}', '0'),
        ('\u{0661}', '1'),
        ('\u{0662}', '2'),
        ('\u{0663}', '3'),
        ('\u{0664}', '4'),
        ('\u{0665}', '5'),
        ('\u{0666}', '6'),
        ('\u{0667}', '7'),
        ('\u{0668}', '8'),
        ('\u{0669}', '9'),
        ('\u{06F0}', '0'),
        ('\u{06F1}', '1'),
        ('\u{06F2}', '2'),
        ('\u{06F3}', '3'),
        ('\u{06F4}', '4'),
        ('\u{06F5}', '5'),
        ('\u{06F6}', '6'),
        ('\u{06F7}', '7'),
        ('\u{06F8}', '8'),
        ('\u{06F9}', '9'),
    ] {
        sequence.push(replace_literal(&from.to_string(), &to.to_string())?);
    }
    Ok(Some(NormalizerWrapper::Sequence(Sequence::new(sequence))))
}

fn replace(pattern: &str, content: &str) -> Result<NormalizerWrapper> {
    Replace::new(ReplacePattern::Regex(pattern.to_string()), content)
        .map(NormalizerWrapper::Replace)
        .map_err(|error| AiError::Invalid(format!("invalid normalizer pattern: {error}")))
}

fn replace_literal(pattern: &str, content: &str) -> Result<NormalizerWrapper> {
    Replace::new(ReplacePattern::String(pattern.to_string()), content)
        .map(NormalizerWrapper::Replace)
        .map_err(|error| AiError::Invalid(format!("invalid normalizer pattern: {error}")))
}

fn is_arabic_diacritic(character: char) -> bool {
    matches!(
        character,
        '\u{0610}'..='\u{061A}'
            | '\u{064B}'..='\u{065F}'
            | '\u{0670}'
            | '\u{06D6}'..='\u{06DC}'
            | '\u{06DF}'..='\u{06E4}'
            | '\u{06E7}'..='\u{06E8}'
            | '\u{06EA}'..='\u{06ED}'
    )
}

fn is_bidi_control(character: char) -> bool {
    matches!(
        character,
        '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_diacritics_tatweel_and_bidi_marks() {
        let input = "أَهْــلاً\u{200F} بِكُمْ";
        assert_eq!(normalize_arabic(input), "اهلا بكم");
    }

    #[test]
    fn folds_alef_and_yaa_and_digits() {
        let input = "إلى ١٢٣ ۱۲۳";
        assert_eq!(normalize_arabic(input), "الى 123 123");
    }

    #[test]
    fn keeps_alef_maqsura_distinct_from_yaa() {
        assert_eq!(normalize_arabic("على إلى هدى"), "على الى هدى");
    }

    #[test]
    fn folds_presentation_forms() {
        assert_eq!(normalize_arabic("ﻻ"), "لا");
        assert_eq!(normalize_arabic("ﻛﺘﺎﺏ"), "كتاب");
    }

    #[test]
    fn keeps_other_arabic_and_latin_text() {
        let input = "Cortex يعمل مع Python 3.";
        assert_eq!(normalize_arabic(input), input);
    }
}
