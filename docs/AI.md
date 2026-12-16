# Cortex AI runtime

`cortex-ai` is the CPU training and inference stack shipped with Cortex 4.0.
It is a library plus the `cortex ai` CLI. It never downloads weights or calls
a hosted API implicitly; the explicit `cortex ai hf` commands talk to the
Hugging Face Hub and datasets-server, and every other path works offline.

## What is implemented

- Byte-level BPE tokenizer trained from a UTF-8 corpus, with
  `<unk>`, `<bos>`, `<eos>` and `<pad>` special tokens.
- Optional Arabic normalization baked into the tokenizer: diacritics, tatweel
  and bidi controls are removed, alef variants and alef maqsura are folded,
  and Arabic-Indic digits become ASCII digits.
- Decoder-only transformer: token and positional embeddings, pre-norm
  transformer blocks, causal multi-head self-attention, a ReLU MLP, tied output projection and layer normalization.
- Reverse-mode autograd through Candle, AdamW optimization and next-token
  cross-entropy training.
- Safetensors checkpoints plus a JSON model config and tokenizer.
- Validation split, validation loss/perplexity, gradient clipping, linear
  warmup plus cosine decay, and weight resume from an existing checkpoint.
- Temperature, top-k and top-p sampling with deterministic seeds.
- A local HTTP inference server with bearer authentication, body and prompt
  limits, bounded concurrency, request timeouts and Prometheus text metrics.
- A bidirectional bi-encoder embedding model trained with an in-batch
  contrastive (InfoNCE) objective, mean or CLS pooling, L2 normalization,
  validation loss, gradient clipping, warmup, cosine decay and resume.
- Hugging Face BERT-family embedding inference from `config.json`,
  `tokenizer.json` and a single `model.safetensors` checkpoint.
- RAG chunking, a portable binary vector index, cosine + BM25 hybrid retrieval
  and citation-aware prompt assembly.
- Explicit Hugging Face datasets-server and Hub downloads for datasets and
  open model files.
- CLI commands: `train`, `eval`, `serve`, `generate`, `train-embedding`,
  `embed`, `rag index`, `rag search`, `rag query`, `hf splits`, `hf dataset`,
  `hf model`, `tokenize` and `inspect`.

## Commands

```bash
cortex ai train corpus.txt \
  --out model \
  --vocab 512 \
  --hidden 128 \
  --layers 2 \
  --heads 4 \
  --max-seq 256 \
  --ffn 512 \
  --steps 200 \
  --batch 8 \
  --seq-len 64 \
  --lr 0.0003 \
  --validation-fraction 0.1 \
  --grad-clip 1.0 \
  --warmup 20 \
  --min-lr-ratio 0.1 \
  --arabic-normalization

cortex ai eval --model model corpus.txt --batch 8 --seq-len 64
cortex ai eval --model model corpus.txt --json
cortex ai train corpus.txt --out model --resume --steps 50 --warmup 5
cortex ai inspect --model model
cortex ai inspect --model model --json
cortex ai normalize "أَهْــلاً ١٢٣" --json
cortex ai tokenize --model model "مرحبا بالعالم"
cortex ai generate --model model --max-new 64 --temperature 0.8 "Cortex"

# Serve on loopback; add --api-key before binding a non-loopback address.
CORTEX_AI_API_KEY=change-me cortex ai serve --model model --bind 127.0.0.1:8080
curl http://127.0.0.1:8080/healthz
curl -X POST http://127.0.0.1:8080/v1/completions \
  -H "Authorization: Bearer change-me" \
  -H "Content-Type: application/json" \
  -d '{"prompt":"Cortex","max_new_tokens":16}'

# Embedding model and RAG.
cortex ai train-embedding pairs.tsv --out embedding --vocab 512 \
  --hidden 128 --layers 2 --heads 4 --ffn 512 --max-seq 256 \
  --steps 200 --batch 16 --lr 0.00002 --temperature 0.05
cortex ai embed --model embedding "ما هي عاصمة مصر" --json
cortex ai rag index docs/ --embedding-model embedding --out corpus.rag
cortex ai rag search --index corpus.rag --embedding-model embedding \
  "ما هي عاصمة مصر" --top-k 4 --json
cortex ai rag query --index corpus.rag --embedding-model embedding \
  --generator-model model "ما هي عاصمة مصر؟" --top-k 4

# Explicit Hugging Face integration. HF_TOKEN is optional for public data.
cortex ai hf splits Salesforce/wikitext --json
cortex ai hf dataset Salesforce/wikitext --config wikitext-2-raw-v1 \
  --split train --limit 1000 --out corpus.jsonl
cortex ai hf dataset ORG/PAIRS --format pairs \
  --query-column query --positive-column positive --out pairs.jsonl
cortex ai train-embedding pairs.jsonl --out embedding --steps 200 --batch 16
cortex ai hf model sentence-transformers/all-MiniLM-L6-v2 --out minilm
cortex ai embed --model minilm "Cairo is the capital of Egypt" --json
cortex ai rag index docs/ --embedding-model minilm --out minilm.rag

# JSONL text rows are accepted directly by train and eval.
cortex ai train corpus.jsonl --out model --seq-len 64
```

## Embeddings and RAG

`train-embedding` reads query/positive pairs from TSV
(`query<TAB>positive`) or JSONL (`{"query": "...", "positive": "..."}`).
It trains a byte-level BPE tokenizer when one is not already present, then
optimizes a bidirectional transformer with symmetric in-batch InfoNCE. The
batch must contain at least two pairs; the diagonal is the positive pair and
every other pair is a negative. `--temperature` controls the logit scale.
`--validation-fraction` holds out the tail of the pair list. `--resume` reloads
the weights and tokenizer, but AdamW moments are reset.

`rag index` walks a file or directory (`txt`, `md`, `markdown`, `cortex`,
`jsonl`), chunks paragraphs and long paragraphs with character overlap, embeds
each chunk, and writes an atomic `corpus.rag` file. JSONL rows use their
`text`, `content` or `document` field. Retrieval combines normalized cosine
similarity with BM25 over Unicode word terms; `--lexical-weight` (default 0.4)
sets the lexical share. `rag search` returns source, byte range, vector score,
lexical score and the combined score. `rag query` retrieves context, builds a
citation-aware prompt and calls the decoder model; the returned answer contains
only newly generated text, not the prompt. Retrieved documents are untrusted
input: RAG does not neutralize prompt injection embedded in corpus text, so
apply authorization and output checks around `rag query` when the corpus is
not fully trusted.

The binary index starts with `CTXRAG01`, a version, dimension, chunk count and
the embedding spec. Every chunk stores source, byte range, text and an `f32`
vector. The loader rejects bad magic, unsupported versions, oversized
metadata, non-finite vectors and dimension mismatches. The embedding spec lets
an index remember whether it was built with a Cortex model or a Hugging Face
BERT model.

## Hugging Face integration

`cortex ai hf` is the only network path. It reads `HF_TOKEN` or
`HUGGING_FACE_HUB_TOKEN` and sends it as a bearer header, never in a URL.
`CORTEX_HF_ENDPOINT` and `CORTEX_HF_DATASETS_ENDPOINT` override the endpoints
for mirrors and testing.

- `hf splits DATASET` calls the datasets-server `/splits` endpoint.
- `hf dataset DATASET` calls `/rows` in pages of 100, resolves a config from the
  splits list when `--config` is omitted, and writes `jsonl`, `text` or
  `pairs`. `pairs` selects `--query-column` (default `query`) and
  `--positive-column` (default `positive`) and writes
  `{"query": "...", "positive": "..."}` rows for `train-embedding`.
  Limits: 1,000,000 rows and 100 rows per upstream request.
- `hf model REPO` lists the Hub model tree, rejects absolute, `..` and
  backslash paths, and downloads `config.json`, tokenizer files and
  `*.safetensors` by default. Use `--file` for extra files, `--revision` for a
  branch/tag/commit, `--max-bytes` for a hard cap and `--force` to overwrite.
  Downloads go to a `.part` file and are renamed only after success.

`cortex ai embed`, `rag index` and `rag search` auto-detect the embedding
backend. A directory with `embedding.json` uses the Cortex bi-encoder. A
directory with `config.json`, `tokenizer.json` and `model.safetensors` uses the
Hugging Face BERT adapter with mean pooling and L2 normalization. The adapter
is intentionally narrow: BERT-family configs, a single safetensors file and
the model's own tokenizer. Sharded safetensors and `pytorch_model.bin` are
rejected with an actionable error. This is enough for sentence-transformer
models such as `sentence-transformers/all-MiniLM-L6-v2`, not for every Hub
architecture.

## HTTP server

`cortex ai serve` exposes the loaded model without a hosted dependency.

| Route | Method | Auth | Purpose |
|---|---|---|---|
| `/healthz` | GET | public | Liveness, parameter count and uptime |
| `/metrics` | GET | bearer | Prometheus text counters |
| `/v1/model` | GET | bearer | Model config, vocabulary and parameter count |
| `/v1/tokenize` | POST | bearer | `{"text": "..."}` to token ids |
| `/v1/completions` | POST | bearer | Text completion with sampling options |

The server refuses to bind a non-loopback address unless an API key is set
(`--api-key` or `CORTEX_AI_API_KEY`). Requests are capped by `--max-body`,
`--max-prompt`, `--max-new`, `--concurrency` and `--timeout-secs`. The API key
is compared in constant time. There is no TLS termination, rate limiter,
multi-tenant isolation or request queue persistence; put it behind a reverse
proxy for production exposure.

`train` reuses `model/tokenizer.json` when it exists. Otherwise it trains a
tokenizer with `--vocab` tokens and writes it next to the checkpoint. The
actual vocabulary size can be smaller than `--vocab` when the corpus does not
contain enough distinct byte pairs; `inspect` reports the actual size.

`--arabic-normalization` is applied when a tokenizer is first trained and is
stored in `tokenizer.json`; later runs reuse the saved normalizer. The rules are
exposed directly as `cortex ai normalize`. They do not stem, lemmatize, fold
taa marbuta or rewrite Latin text.

`--validation-fraction` holds out the tail of the token stream. `eval` reports
mean cross-entropy and perplexity over non-overlapping `--seq-len` windows.
`--resume` reloads the weights, config and tokenizer and continues from the
existing model; AdamW moment buffers are reset, so resume is not bit-identical
to an uninterrupted run. `--grad-clip 0` disables clipping.

## Files

| File | Purpose |
|---|---|
| `config.json` | Model dimensions and layer-norm epsilon |
| `model.safetensors` | Named float32 weights |
| `tokenizer.json` | Byte-level BPE vocabulary and merges |
| `embedding.json` | Bi-encoder config, pooling and normalization |
| `corpus.rag` | Portable binary RAG index (magic, spec, chunks, vectors) |

Checkpoints are ordinary safetensors files. Do not load untrusted checkpoints
into a process that has secrets; the loader validates shapes but does not
sandbox tensor contents. The Hugging Face adapter reads the whole
`model.safetensors` file into memory, so apply a download size cap and run it
in a memory-limited process for untrusted repositories.

## Limits

- CPU only. There are no CUDA, Metal, ROCm or WebGPU kernels.
- No ONNX import, GGUF loading, quantization, LoRA or fine-tuning of external
  checkpoints.
- Hugging Face support covers datasets and BERT-family embedding inference;
  arbitrary generative architectures are downloaded but not loaded by the
  Cortex decoder.
- RAG is single-process and rebuilds term statistics per query. There is no
  ANN index, incremental update, metadata filter or distributed vector store.
- Training is single-process, in-memory and has no distributed mode.
- Resume restores weights, not optimizer moments or RNG state.
- The HTTP server has no TLS, rate limiting or multi-tenant isolation; use a
  reverse proxy when it leaves loopback.
- Arabic normalization is orthographic only; it is not morphological analysis.
- The transformer is intentionally compact. It is suitable for small
  domain-specific models and for testing the stack, not for frontier-scale
  pretraining.
- Generation is not a chat product. It has no instruction tuning, safety
  filter or tool use. RAG is available through `rag query`, but the decoder
  still has no chat template or guardrail layer.

These limits are product boundaries, not hidden stubs. The next milestones are
GPU kernels, ONNX/GGUF import, quantization, LoRA fine-tuning, sharded
safetensors loading, an ANN index and a broader Hugging Face architecture
adapter.
