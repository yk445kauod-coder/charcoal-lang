//! Retrieval-augmented generation: chunking, a portable vector index and
//! prompt assembly.

use std::fs;
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::embedding::{Embedder, EmbeddingSpec};
use crate::{
    AiError, GenerateOptions, Result, TOKENIZER_FILE, Tokenizer, generate_completion_from_dir,
    load_embedder, load_tokenizer,
};

const RAG_MAGIC: &[u8; 8] = b"CTXRAG01";
const RAG_VERSION: u32 = 1;
const MAX_CONFIG_BYTES: usize = 1 << 20;
const MAX_CHUNKS: usize = 1_000_000;
const MAX_TEXT_BYTES: usize = 16 << 20;
const MAX_DIMENSION: usize = 65_536;
const MAX_INDEX_BYTES: u64 = 8 << 30;
const MAX_DOCUMENT_BYTES: u64 = 256 << 20;
const MAX_DOCUMENTS: usize = 100_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ChunkOptions {
    pub max_chars: usize,
    pub overlap_chars: usize,
}

impl Default for ChunkOptions {
    fn default() -> Self {
        Self {
            max_chars: 800,
            overlap_chars: 120,
        }
    }
}

impl ChunkOptions {
    pub fn validate(&self) -> Result<()> {
        if self.max_chars < 16 {
            return Err(AiError::Invalid(
                "chunk max_chars must be at least 16".into(),
            ));
        }
        if self.overlap_chars >= self.max_chars {
            return Err(AiError::Invalid(
                "chunk overlap_chars must be smaller than max_chars".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct Document {
    pub source: String,
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RagChunk {
    pub id: u64,
    pub source: String,
    pub text: String,
    pub start: usize,
    pub end: usize,
    pub vector: Vec<f32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RagIndex {
    pub embedding: EmbeddingSpec,
    pub chunks: Vec<RagChunk>,
}

#[derive(Clone, Debug, Serialize)]
pub struct SearchHit {
    pub id: u64,
    pub source: String,
    pub text: String,
    pub start: usize,
    pub end: usize,
    pub score: f32,
    pub vector_score: f32,
    pub lexical_score: f32,
}

#[derive(Clone, Debug)]
pub struct SearchOptions {
    pub top_k: usize,
    pub min_score: f32,
    /// Weight of lexical BM25 relative to cosine similarity, in [0, 1].
    pub lexical_weight: f32,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            top_k: 4,
            min_score: 0.0,
            lexical_weight: 0.4,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct RagAnswer {
    pub answer: String,
    pub prompt: String,
    pub sources: Vec<SearchHit>,
}

#[derive(Clone, Debug)]
pub struct RagOptions {
    pub top_k: usize,
    pub min_score: f32,
    pub lexical_weight: f32,
    pub max_context_chars: usize,
    pub generate: GenerateOptions,
}

impl Default for RagOptions {
    fn default() -> Self {
        Self {
            top_k: 4,
            min_score: 0.0,
            lexical_weight: 0.4,
            max_context_chars: 4000,
            generate: GenerateOptions::default(),
        }
    }
}

impl RagIndex {
    pub fn build(
        model: &dyn Embedder,
        tokenizer: &Tokenizer,
        documents: &[Document],
        options: &ChunkOptions,
    ) -> Result<Self> {
        options.validate()?;
        let mut chunks = Vec::new();
        for document in documents {
            for (start, end, text) in chunk_text(&document.text, options)? {
                if chunks.len() >= MAX_CHUNKS {
                    return Err(AiError::Invalid(format!(
                        "RAG index exceeds {MAX_CHUNKS} chunks"
                    )));
                }
                chunks.push((document.source.clone(), start, end, text));
            }
        }
        if chunks.is_empty() {
            return Err(AiError::Invalid(
                "RAG index has no text chunks; corpus is empty".into(),
            ));
        }
        let texts: Vec<String> = chunks.iter().map(|chunk| chunk.3.clone()).collect();
        let vectors = model.embed_texts(tokenizer, &texts)?;
        if vectors.len() != chunks.len() {
            return Err(AiError::Invalid(
                "embedding model returned the wrong number of vectors".into(),
            ));
        }
        let dimension = model.embedding_dim();
        let mut indexed = Vec::with_capacity(chunks.len());
        for (id, ((source, start, end, text), vector)) in
            chunks.into_iter().zip(vectors).enumerate()
        {
            if vector.len() != dimension {
                return Err(AiError::Invalid(format!(
                    "embedding vector has length {}, expected {dimension}",
                    vector.len()
                )));
            }
            indexed.push(RagChunk {
                id: id as u64,
                source,
                text,
                start,
                end,
                vector,
            });
        }
        Ok(Self {
            embedding: model.spec().clone(),
            chunks: indexed,
        })
    }

    pub fn dimension(&self) -> usize {
        self.embedding.dimension
    }

    /// Add documents to an existing index without re-embedding old chunks.
    pub fn add_documents(
        &mut self,
        model: &dyn Embedder,
        tokenizer: &Tokenizer,
        documents: &[Document],
        options: &ChunkOptions,
    ) -> Result<usize> {
        options.validate()?;
        if model.embedding_dim() != self.dimension() {
            return Err(AiError::Invalid(format!(
                "embedding dimension {} does not match index dimension {}",
                model.embedding_dim(),
                self.dimension()
            )));
        }
        let mut pending = Vec::new();
        for document in documents {
            for (start, end, text) in chunk_text(&document.text, options)? {
                pending.push((document.source.clone(), start, end, text));
            }
        }
        if self.chunks.len() + pending.len() > MAX_CHUNKS {
            return Err(AiError::Invalid(format!(
                "RAG index exceeds {MAX_CHUNKS} chunks"
            )));
        }
        if pending.is_empty() {
            return Ok(0);
        }
        let texts: Vec<String> = pending.iter().map(|chunk| chunk.3.clone()).collect();
        let vectors = model.embed_texts(tokenizer, &texts)?;
        if vectors.len() != pending.len() {
            return Err(AiError::Invalid(
                "embedding model returned the wrong number of vectors".into(),
            ));
        }
        let next_id = self
            .chunks
            .iter()
            .map(|chunk| chunk.id)
            .max()
            .map_or(0, |id| id + 1);
        let added = pending.len();
        for (offset, ((source, start, end, text), vector)) in
            pending.into_iter().zip(vectors).enumerate()
        {
            if vector.len() != self.dimension() {
                return Err(AiError::Invalid(format!(
                    "embedding vector has length {}, expected {}",
                    vector.len(),
                    self.dimension()
                )));
            }
            self.chunks.push(RagChunk {
                id: next_id + offset as u64,
                source,
                text,
                start,
                end,
                vector,
            });
        }
        Ok(added)
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if self.chunks.len() > MAX_CHUNKS {
            return Err(AiError::Invalid(format!(
                "RAG index exceeds {MAX_CHUNKS} chunks"
            )));
        }
        if self.dimension() == 0 || self.dimension() > MAX_DIMENSION {
            return Err(AiError::Invalid(format!(
                "RAG dimension {} is outside 1..={MAX_DIMENSION}",
                self.dimension()
            )));
        }
        let config = serde_json::to_vec(&self.embedding)?;
        if config.len() > MAX_CONFIG_BYTES {
            return Err(AiError::Invalid("RAG embedding config is too large".into()));
        }
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            fs::create_dir_all(parent)?;
        }
        let temporary = path.with_file_name(format!(
            ".{}.tmp",
            path.file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("cortex-rag")
        ));
        let file = fs::File::create(&temporary)?;
        let mut writer = BufWriter::new(file);
        writer.write_all(RAG_MAGIC)?;
        writer.write_all(&RAG_VERSION.to_le_bytes())?;
        writer.write_all(&(self.dimension() as u32).to_le_bytes())?;
        writer.write_all(&(self.chunks.len() as u64).to_le_bytes())?;
        writer.write_all(&(config.len() as u32).to_le_bytes())?;
        writer.write_all(&config)?;
        for chunk in &self.chunks {
            if chunk.vector.len() != self.dimension() {
                return Err(AiError::Invalid(format!(
                    "chunk {} has dimension {}, expected {}",
                    chunk.id,
                    chunk.vector.len(),
                    self.dimension()
                )));
            }
            let source = chunk.source.as_bytes();
            let text = chunk.text.as_bytes();
            if source.len() > MAX_TEXT_BYTES || text.len() > MAX_TEXT_BYTES {
                return Err(AiError::Invalid(format!(
                    "chunk {} metadata is too large",
                    chunk.id
                )));
            }
            writer.write_all(&chunk.id.to_le_bytes())?;
            writer.write_all(&chunk.start.to_le_bytes())?;
            writer.write_all(&chunk.end.to_le_bytes())?;
            writer.write_all(&(source.len() as u32).to_le_bytes())?;
            writer.write_all(&(text.len() as u32).to_le_bytes())?;
            writer.write_all(source)?;
            writer.write_all(text)?;
            for value in &chunk.vector {
                if !value.is_finite() {
                    return Err(AiError::Invalid(format!(
                        "chunk {} contains a non-finite embedding",
                        chunk.id
                    )));
                }
                writer.write_all(&value.to_le_bytes())?;
            }
        }
        writer.flush()?;
        drop(writer);
        fs::rename(&temporary, path)?;
        Ok(())
    }

    pub fn load(path: &Path) -> Result<Self> {
        let metadata = fs::metadata(path)?;
        if metadata.len() > MAX_INDEX_BYTES {
            return Err(AiError::Invalid(format!(
                "RAG index is larger than {MAX_INDEX_BYTES} bytes"
            )));
        }
        let file = fs::File::open(path)?;
        let mut reader = BufReader::new(file);
        let mut magic = [0u8; 8];
        reader.read_exact(&mut magic)?;
        if &magic != RAG_MAGIC {
            return Err(AiError::Invalid("not a Cortex RAG index".into()));
        }
        let version = read_u32(&mut reader)?;
        if version != RAG_VERSION {
            return Err(AiError::Invalid(format!(
                "unsupported RAG index version {version}"
            )));
        }
        let dimension = read_u32(&mut reader)? as usize;
        if dimension == 0 || dimension > MAX_DIMENSION {
            return Err(AiError::Invalid(format!(
                "invalid RAG dimension {dimension}"
            )));
        }
        let chunk_count = read_u64(&mut reader)? as usize;
        if chunk_count > MAX_CHUNKS {
            return Err(AiError::Invalid(format!(
                "RAG index has too many chunks: {chunk_count}"
            )));
        }
        let config_len = read_u32(&mut reader)? as usize;
        if config_len == 0 || config_len > MAX_CONFIG_BYTES {
            return Err(AiError::Invalid("invalid RAG config length".into()));
        }
        let mut config = vec![0u8; config_len];
        reader.read_exact(&mut config)?;
        let embedding: EmbeddingSpec = serde_json::from_slice(&config)?;
        embedding.validate()?;
        if embedding.dimension != dimension {
            return Err(AiError::Invalid(format!(
                "RAG config dimension {} does not match header {dimension}",
                embedding.dimension
            )));
        }
        let mut chunks = Vec::with_capacity(chunk_count);
        for _ in 0..chunk_count {
            let id = read_u64(&mut reader)?;
            let start = read_u64(&mut reader)? as usize;
            let end = read_u64(&mut reader)? as usize;
            let source_len = read_u32(&mut reader)? as usize;
            let text_len = read_u32(&mut reader)? as usize;
            if source_len > MAX_TEXT_BYTES || text_len > MAX_TEXT_BYTES {
                return Err(AiError::Invalid("RAG chunk metadata is too large".into()));
            }
            let mut source = vec![0u8; source_len];
            let mut text = vec![0u8; text_len];
            reader.read_exact(&mut source)?;
            reader.read_exact(&mut text)?;
            let source = String::from_utf8(source)
                .map_err(|_| AiError::Invalid("RAG source is not UTF-8".into()))?;
            let text = String::from_utf8(text)
                .map_err(|_| AiError::Invalid("RAG chunk is not UTF-8".into()))?;
            let mut vector = Vec::with_capacity(dimension);
            for _ in 0..dimension {
                let value = read_f32(&mut reader)?;
                if !value.is_finite() {
                    return Err(AiError::Invalid(
                        "RAG index contains a non-finite vector".into(),
                    ));
                }
                vector.push(value);
            }
            chunks.push(RagChunk {
                id,
                source,
                text,
                start,
                end,
                vector,
            });
        }
        Ok(Self { embedding, chunks })
    }

    pub fn search(
        &self,
        model: &dyn Embedder,
        tokenizer: &Tokenizer,
        question: &str,
        top_k: usize,
        min_score: f32,
    ) -> Result<Vec<SearchHit>> {
        self.search_with_options(
            model,
            tokenizer,
            question,
            &SearchOptions {
                top_k,
                min_score,
                ..SearchOptions::default()
            },
        )
    }

    pub fn search_with_options(
        &self,
        model: &dyn Embedder,
        tokenizer: &Tokenizer,
        question: &str,
        options: &SearchOptions,
    ) -> Result<Vec<SearchHit>> {
        if question.trim().is_empty() {
            return Err(AiError::Invalid("RAG question is empty".into()));
        }
        if options.top_k == 0 || options.top_k > 1000 {
            return Err(AiError::Invalid("top_k must be in 1..=1000".into()));
        }
        if !options.min_score.is_finite() {
            return Err(AiError::Invalid("min_score must be finite".into()));
        }
        if !(0.0..=1.0).contains(&options.lexical_weight) || !options.lexical_weight.is_finite() {
            return Err(AiError::Invalid(
                "lexical_weight must be between 0 and 1".into(),
            ));
        }
        if self.dimension() != model.embedding_dim() {
            return Err(AiError::Invalid(format!(
                "index dimension {} does not match embedding model {}",
                self.dimension(),
                model.embedding_dim()
            )));
        }
        let mut query = model.embed_text(tokenizer, question)?;
        normalize(&mut query)?;
        let query_terms = terms(question);
        let chunk_terms: Vec<Vec<String>> =
            self.chunks.iter().map(|chunk| terms(&chunk.text)).collect();
        let lexical = bm25(&query_terms, &chunk_terms);
        let lexical_max = lexical.iter().copied().fold(0.0f32, f32::max);
        let mut hits = Vec::with_capacity(self.chunks.len());
        for (position, chunk) in self.chunks.iter().enumerate() {
            let mut vector = chunk.vector.clone();
            normalize(&mut vector)?;
            let vector_score = query
                .iter()
                .zip(vector.iter())
                .map(|(left, right)| left * right)
                .sum::<f32>();
            let lexical_score = if lexical_max > 0.0 {
                lexical[position] / lexical_max
            } else {
                0.0
            };
            let vector_unit = ((vector_score + 1.0) * 0.5).clamp(0.0, 1.0);
            let score = (1.0 - options.lexical_weight) * vector_unit
                + options.lexical_weight * lexical_score;
            if score >= options.min_score {
                hits.push(SearchHit {
                    id: chunk.id,
                    source: chunk.source.clone(),
                    text: chunk.text.clone(),
                    start: chunk.start,
                    end: chunk.end,
                    score,
                    vector_score,
                    lexical_score,
                });
            }
        }
        hits.sort_by(|left, right| {
            right
                .score
                .total_cmp(&left.score)
                .then_with(|| left.id.cmp(&right.id))
        });
        hits.truncate(options.top_k.min(hits.len()));
        Ok(hits)
    }
}

fn terms(text: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut current = String::new();
    for character in text.chars() {
        if character.is_alphanumeric() {
            for lowercase in character.to_lowercase() {
                current.push(lowercase);
            }
        } else if !current.is_empty() {
            result.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        result.push(current);
    }
    result
}

fn bm25(query: &[String], documents: &[Vec<String>]) -> Vec<f32> {
    if query.is_empty() || documents.is_empty() {
        return vec![0.0; documents.len()];
    }
    let average_length =
        documents.iter().map(Vec::len).sum::<usize>() as f32 / documents.len() as f32;
    let average_length = average_length.max(1.0);
    let k1 = 1.2f32;
    let b = 0.75f32;
    let mut scores = vec![0.0f32; documents.len()];
    let mut seen = std::collections::HashSet::new();
    for term in query {
        if !seen.insert(term) {
            continue;
        }
        let document_frequency = documents
            .iter()
            .filter(|document| document.iter().any(|candidate| candidate == term))
            .count();
        if document_frequency == 0 {
            continue;
        }
        let idf = (1.0
            + (documents.len() as f32 - document_frequency as f32 + 0.5)
                / (document_frequency as f32 + 0.5))
            .ln();
        for (position, document) in documents.iter().enumerate() {
            let frequency = document
                .iter()
                .filter(|candidate| *candidate == term)
                .count() as f32;
            if frequency == 0.0 {
                continue;
            }
            let denominator =
                frequency + k1 * (1.0 - b + b * document.len() as f32 / average_length);
            scores[position] += idf * frequency * (k1 + 1.0) / denominator;
        }
    }
    scores
}

pub fn chunk_text(text: &str, options: &ChunkOptions) -> Result<Vec<(usize, usize, String)>> {
    options.validate()?;
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut chunks = Vec::new();
    let mut paragraph_start = 0usize;
    for paragraph in text.split("\n\n") {
        let paragraph_end = paragraph_start + paragraph.len();
        let trimmed_start = paragraph_start + paragraph.len() - paragraph.trim_start().len();
        let trimmed_end = paragraph_end - (paragraph.len() - paragraph.trim_end().len());
        if trimmed_start < trimmed_end {
            if trimmed_end - trimmed_start <= options.max_chars {
                chunks.push((
                    trimmed_start,
                    trimmed_end,
                    text[trimmed_start..trimmed_end].to_string(),
                ));
            } else {
                chunks.extend(split_long(text, trimmed_start, trimmed_end, options)?);
            }
        }
        paragraph_start = paragraph_end + 2;
    }
    Ok(chunks)
}

fn split_long(
    text: &str,
    start: usize,
    end: usize,
    options: &ChunkOptions,
) -> Result<Vec<(usize, usize, String)>> {
    let slice = &text[start..end];
    let boundaries: Vec<usize> = slice
        .char_indices()
        .map(|(offset, _)| offset)
        .chain(std::iter::once(slice.len()))
        .collect();
    let char_count = boundaries.len() - 1;
    if char_count <= options.max_chars {
        return Ok(vec![(start, end, slice.to_string())]);
    }
    let mut chunks = Vec::new();
    let mut first = 0usize;
    while first < char_count {
        let last = (first + options.max_chars).min(char_count);
        let byte_start = start + boundaries[first];
        let byte_end = start + boundaries[last];
        chunks.push((byte_start, byte_end, text[byte_start..byte_end].to_string()));
        if last == char_count {
            break;
        }
        let next = last.saturating_sub(options.overlap_chars);
        first = next.max(first + 1);
    }
    Ok(chunks)
}

pub fn collect_documents(path: &Path) -> Result<Vec<Document>> {
    let mut files = Vec::new();
    collect_paths(path, &mut files)?;
    files.sort();
    let mut documents = Vec::new();
    let mut total = 0u64;
    for file in files {
        let metadata = fs::metadata(&file)?;
        if metadata.len() > MAX_DOCUMENT_BYTES {
            return Err(AiError::Invalid(format!(
                "{} is larger than {MAX_DOCUMENT_BYTES} bytes",
                file.display()
            )));
        }
        total += metadata.len();
        if total > MAX_DOCUMENT_BYTES * 4 {
            return Err(AiError::Invalid(
                "RAG corpus is larger than the supported total size".into(),
            ));
        }
        let text = fs::read_to_string(&file)?;
        if file.extension().and_then(|extension| extension.to_str()) == Some("jsonl") {
            for (line_number, line) in text.lines().enumerate() {
                let line = line.trim();
                if line.is_empty() {
                    continue;
                }
                let value: serde_json::Value = serde_json::from_str(line).map_err(|error| {
                    AiError::Invalid(format!(
                        "{} line {}: {error}",
                        file.display(),
                        line_number + 1
                    ))
                })?;
                let content = value
                    .get("text")
                    .or_else(|| value.get("content"))
                    .or_else(|| value.get("document"))
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| {
                        AiError::Invalid(format!(
                            "{} line {} has no text field",
                            file.display(),
                            line_number + 1
                        ))
                    })?;
                documents.push(Document {
                    source: format!("{}#{}", file.display(), line_number + 1),
                    text: content.to_string(),
                });
                if documents.len() > MAX_DOCUMENTS {
                    return Err(AiError::Invalid("RAG corpus has too many documents".into()));
                }
            }
        } else {
            documents.push(Document {
                source: file.display().to_string(),
                text,
            });
            if documents.len() > MAX_DOCUMENTS {
                return Err(AiError::Invalid("RAG corpus has too many documents".into()));
            }
        }
    }
    if documents.is_empty() {
        return Err(AiError::Invalid(
            "RAG corpus contains no .txt, .md, .cortex or .jsonl files".into(),
        ));
    }
    Ok(documents)
}

fn collect_paths(path: &Path, files: &mut Vec<PathBuf>) -> Result<()> {
    if path.is_file() {
        files.push(path.to_path_buf());
        return Ok(());
    }
    if !path.is_dir() {
        return Err(AiError::Invalid(format!(
            "{} is not a file or directory",
            path.display()
        )));
    }
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_paths(&path, files)?;
        } else if matches!(
            path.extension().and_then(|extension| extension.to_str()),
            Some("txt" | "md" | "markdown" | "cortex" | "jsonl")
        ) {
            files.push(path);
        }
    }
    Ok(())
}

pub fn index_from_dir(
    corpus: &Path,
    embedding_dir: &Path,
    out: &Path,
    options: &ChunkOptions,
) -> Result<RagIndex> {
    let model = load_embedder(embedding_dir)?;
    let tokenizer = load_tokenizer(&embedding_dir.join(TOKENIZER_FILE))?;
    let documents = collect_documents(corpus)?;
    let index = RagIndex::build(model.as_ref(), &tokenizer, &documents, options)?;
    index.save(out)?;
    Ok(index)
}

pub fn add_to_index_from_dir(
    index_path: &Path,
    corpus: &Path,
    embedding_dir: &Path,
    options: &ChunkOptions,
) -> Result<(RagIndex, usize)> {
    let mut index = RagIndex::load(index_path)?;
    let model = load_embedder(embedding_dir)?;
    let tokenizer = load_tokenizer(&embedding_dir.join(TOKENIZER_FILE))?;
    let documents = collect_documents(corpus)?;
    let added = index.add_documents(model.as_ref(), &tokenizer, &documents, options)?;
    index.save(index_path)?;
    Ok((index, added))
}

pub fn search_from_index(
    index_path: &Path,
    embedding_dir: &Path,
    question: &str,
    top_k: usize,
    min_score: f32,
) -> Result<Vec<SearchHit>> {
    search_from_index_with_options(
        index_path,
        embedding_dir,
        question,
        &SearchOptions {
            top_k,
            min_score,
            ..SearchOptions::default()
        },
    )
}

pub fn search_from_index_with_options(
    index_path: &Path,
    embedding_dir: &Path,
    question: &str,
    options: &SearchOptions,
) -> Result<Vec<SearchHit>> {
    let index = RagIndex::load(index_path)?;
    let model = load_embedder(embedding_dir)?;
    let tokenizer = load_tokenizer(&embedding_dir.join(TOKENIZER_FILE))?;
    index.search_with_options(model.as_ref(), &tokenizer, question, options)
}

pub fn build_prompt(
    question: &str,
    hits: &[SearchHit],
    max_context_chars: usize,
) -> Result<String> {
    if question.trim().is_empty() {
        return Err(AiError::Invalid("RAG question is empty".into()));
    }
    if max_context_chars < 128 {
        return Err(AiError::Invalid(
            "max_context_chars must be at least 128".into(),
        ));
    }
    let mut context = String::new();
    for (position, hit) in hits.iter().enumerate() {
        let remaining = max_context_chars.saturating_sub(context.len());
        if remaining < 64 {
            break;
        }
        let excerpt: String = hit
            .text
            .chars()
            .take(remaining.saturating_sub(80))
            .collect();
        context.push_str(&format!(
            "[{}] {} (chars {}..{})\n{}\n\n",
            position + 1,
            hit.source,
            hit.start,
            hit.end,
            excerpt
        ));
    }
    Ok(format!(
        "Answer the question using only the context below.\n\
         Cite sources as [1], [2], and say you do not know when the context is insufficient.\n\n\
         Context:\n{context}Question: {question}\nAnswer:"
    ))
}

pub fn query_rag(
    index_path: &Path,
    embedding_dir: &Path,
    generator_dir: &Path,
    question: &str,
    options: &RagOptions,
) -> Result<RagAnswer> {
    let hits = search_from_index_with_options(
        index_path,
        embedding_dir,
        question,
        &SearchOptions {
            top_k: options.top_k,
            min_score: options.min_score,
            lexical_weight: options.lexical_weight,
        },
    )?;
    let prompt = build_prompt(question, &hits, options.max_context_chars)?;
    let answer = generate_completion_from_dir(generator_dir, &prompt, &options.generate)?;
    Ok(RagAnswer {
        answer,
        prompt,
        sources: hits,
    })
}

fn normalize(vector: &mut [f32]) -> Result<()> {
    let norm = vector.iter().map(|value| value * value).sum::<f32>().sqrt();
    if !norm.is_finite() {
        return Err(AiError::Invalid(
            "embedding vector contains non-finite values".into(),
        ));
    }
    if norm > 0.0 {
        for value in vector {
            *value /= norm;
        }
    }
    Ok(())
}

fn read_u32(reader: &mut impl Read) -> Result<u32> {
    let mut bytes = [0u8; 4];
    reader.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

fn read_u64(reader: &mut impl Read) -> Result<u64> {
    let mut bytes = [0u8; 8];
    reader.read_exact(&mut bytes)?;
    Ok(u64::from_le_bytes(bytes))
}

fn read_f32(reader: &mut impl Read) -> Result<f32> {
    Ok(f32::from_bits(read_u32(reader)?))
}

pub fn validate_output_path(path: &Path) -> Result<()> {
    for component in path.components() {
        if matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        ) {
            return Err(AiError::Invalid(
                "RAG output path must stay relative to the current directory".into(),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embedding::EmbeddingModel;
    use crate::{EmbeddingConfig, ModelConfig, train_tokenizer};

    fn tiny_embedding() -> EmbeddingModel {
        EmbeddingModel::new(EmbeddingConfig::new(ModelConfig {
            vocab_size: 300,
            hidden_size: 16,
            num_layers: 1,
            num_heads: 4,
            max_seq_len: 32,
            intermediate_size: 32,
            layer_norm_eps: 1e-5,
        }))
        .unwrap()
    }

    #[test]
    fn chunks_utf8_with_overlap() {
        let text = "مرحبا بالعالم. ".repeat(20);
        let chunks = chunk_text(
            &text,
            &ChunkOptions {
                max_chars: 40,
                overlap_chars: 8,
            },
        )
        .unwrap();
        assert!(chunks.len() > 1);
        for (start, end, chunk) in &chunks {
            assert_eq!(&text[*start..*end], chunk);
            assert!(chunk.chars().count() <= 40);
        }
    }

    #[test]
    fn index_roundtrip_and_search() {
        let dir = tempfile::tempdir().unwrap();
        let tokenizer =
            train_tokenizer("Cairo is the capital of Egypt. Paris is in France.", 300).unwrap();
        let model = tiny_embedding();
        let documents = vec![
            Document {
                source: "egypt.txt".into(),
                text: "Cairo is the capital of Egypt and lies on the Nile.".into(),
            },
            Document {
                source: "france.txt".into(),
                text: "Paris is the capital of France and lies on the Seine.".into(),
            },
        ];
        let index =
            RagIndex::build(&model, &tokenizer, &documents, &ChunkOptions::default()).unwrap();
        assert_eq!(index.chunks.len(), 2);
        let path = dir.path().join("index.rag");
        index.save(&path).unwrap();
        let loaded = RagIndex::load(&path).unwrap();
        assert_eq!(loaded.chunks.len(), 2);
        // A tiny untrained embedding model has no useful semantics; use the
        // lexical half alone so the ranking is deterministic.
        let hits = loaded
            .search_with_options(
                &model,
                &tokenizer,
                "capital of Egypt",
                &SearchOptions {
                    top_k: 2,
                    min_score: -1.0,
                    lexical_weight: 1.0,
                },
            )
            .unwrap();
        assert_eq!(hits.len(), 2);
        assert!(hits[0].score >= hits[1].score);
        assert_eq!(hits[0].source, "egypt.txt");
    }

    #[test]
    fn incremental_add_keeps_existing_chunks_and_ids() {
        let tokenizer =
            train_tokenizer("Cairo is the capital of Egypt. Rome is in Italy.", 300).unwrap();
        let model = tiny_embedding();
        let mut index = RagIndex::build(
            &model,
            &tokenizer,
            &[Document {
                source: "egypt.txt".into(),
                text: "Cairo is the capital of Egypt.".into(),
            }],
            &ChunkOptions::default(),
        )
        .unwrap();
        let first_id = index.chunks[0].id;
        let added = index
            .add_documents(
                &model,
                &tokenizer,
                &[Document {
                    source: "italy.txt".into(),
                    text: "Rome is the capital of Italy.".into(),
                }],
                &ChunkOptions::default(),
            )
            .unwrap();
        assert_eq!(added, 1);
        assert_eq!(index.chunks.len(), 2);
        assert_eq!(index.chunks[0].id, first_id);
        assert_eq!(index.chunks[1].id, first_id + 1);
        assert_eq!(index.chunks[1].source, "italy.txt");
    }

    #[test]
    fn prompt_contains_citations_and_question() {
        let hits = vec![SearchHit {
            id: 1,
            source: "doc.md".into(),
            text: "Cortex supports retrieval.".into(),
            start: 0,
            end: 27,
            score: 0.9,
            vector_score: 0.8,
            lexical_score: 0.9,
        }];
        let prompt = build_prompt("What does Cortex support?", &hits, 512).unwrap();
        assert!(prompt.contains("[1] doc.md"));
        assert!(prompt.contains("What does Cortex support?"));
    }

    #[test]
    fn rejects_corrupt_index() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("bad.rag");
        std::fs::write(&path, b"not an index").unwrap();
        assert!(RagIndex::load(&path).is_err());
    }
}
