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
- Hugging Face embedding inference for BERT, XLM-RoBERTa and DistilBERT from
  `config.json`, `tokenizer.json` and a single or sharded safetensors
  checkpoint, or `pytorch_model.bin`.
- Hugging Face causal inference for Llama and Mistral checkpoints through
  `cortex ai generate`, `rag query` and the HTTP server.
- RAG chunking, a portable binary vector index, cosine + BM25 hybrid retrieval
  and citation-aware prompt assembly.
- Explicit Hugging Face datasets-server and Hub downloads for datasets and
  open model files.
- CLI commands: `train`, `finetune`, `quantize`, `self-improve`, `chat`, `eval`,
  `serve`, `generate`, `train-embedding`, `embed`, `rag index`, `rag add`,
  `rag search`, `rag query`, `hf splits`, `hf dataset`, `hf model`, `tokenize`
  and `inspect`.
- LoRA adapters, 4-bit and 8-bit weight-only quantization, QLoRA (quantized
  base plus LoRA), instruction/chat JSONL formatting, a local chat loop and
  self-training from local documentation.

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
cortex ai rag add more-docs/ --index corpus.rag --embedding-model embedding
cortex ai rag search --index corpus.rag --embedding-model embedding \
  "ما هي عاصمة مصر" --top-k 4 --json
cortex ai rag query --index corpus.rag --embedding-model embedding \
  --generator-model model "ما هي عاصمة مصر؟" --top-k 4

# Hugging Face causal generation; the model directory is auto-detected.
cortex ai hf model hf-internal-testing/tiny-random-LlamaForCausalLM --out tiny-llama
cortex ai generate --model tiny-llama --max-new 16 --stop "</s>" "Cairo"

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

## Fine-tuning, LoRA, QLoRA and chat

`finetune` loads an existing Cortex or Hugging Face checkpoint instead of
starting from random weights. Cortex checkpoints train every weight with
`--full`, or only low-rank adapters by default:

```bash
# LoRA on a Cortex checkpoint.
cortex ai finetune chat.jsonl --model base --out tuned \
  --format chat --steps 200 --lora-rank 8 --lora-alpha 16

# QLoRA: quantize the base to 4 bits, then train LoRA adapters.
cortex ai finetune chat.jsonl --model base --out tuned-q4 \
  --format chat --steps 200 --qlora-bits 4

# Full fine-tuning of a Cortex checkpoint.
cortex ai finetune data.txt --model base --out full --full --steps 100

# Post-training weight-only quantization (4 or 8 bits).
cortex ai quantize --model tuned --out tuned-q8 --bits 8
cortex ai inspect --model tuned-q8 --json

# Interactive chat. Auto-detects ChatML for instruct models.
cortex ai chat --model tuned --max-new 128 --temperature 0.7
cortex ai chat --model tuned --json
```

`--format` is `text`, `instruction` or `chat`. Instruction rows use
`instruction`/`input`/`output` (or `prompt`/`response`); chat rows use
`{"messages":[{"role":"user","content":"..."},{"role":"assistant","content":"..."}]}`.
Chat data is rendered with `<|role|>` markers for Cortex models and ChatML
`<|im_start|>` for models whose tokenizer contains those control tokens.

Hugging Face Llama/Mistral checkpoints can be fully fine-tuned with `--full`.
Their BF16/F16 weights are converted to F32 for training and saved as F32
safetensors. Hugging Face LoRA/QLoRA is not implemented yet; use a Cortex
checkpoint for adapter training. Sharded and PyTorch HF checkpoints remain
inference-only.

`chat` keeps a short conversation history, applies the detected template and
trims control tokens from the answer. Add `--embedding-model` and
`--rag-index` to ground each turn in retrieved documentation; sources are
returned in JSON mode. `serve` exposes the same chat path over HTTP.

`self-improve` builds instruction/response pairs from local documentation and
runs one or more fine-tuning iterations:

```bash
cortex ai self-improve docs/ --model base --out improved \
  --steps 20 --lora-rank 8 --iterations 2 --max-examples 200
```

The data builder is extractive: it asks the model to explain a passage or
answer a question using a sentence from the documentation. It does not call an
external model, Python or another language. This is a local self-training
loop, not RLHF or a guarantee of better reasoning; inspect the output and keep
the best checkpoint.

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
each chunk, and writes an atomic `corpus.rag` file. `rag add` embeds only new
documents and appends them to an existing index, preserving old chunk ids.
JSONL rows use their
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
embedding model.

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
  safetensors (or `pytorch_model.bin` when no safetensors exists) by default.
  Use `--file` for extra files, `--revision` for a
  branch/tag/commit, `--max-bytes` for a hard cap and `--force` to overwrite.
  Downloads go to a `.part` file and are renamed only after success.

`cortex ai embed`, `rag index` and `rag search` auto-detect the embedding
backend. A directory with `embedding.json` uses the Cortex bi-encoder. A
directory with `config.json`, `tokenizer.json` and a checkpoint uses the
Hugging Face adapter with mean pooling and L2 normalization. Supported
`model_type` values are `bert`, `xlm-roberta` and `distilbert`. The loader
accepts a single `model.safetensors`, a `model.safetensors.index.json` shard
index, or `pytorch_model.bin`; it uses the model's own tokenizer. This covers
`all-MiniLM-L6-v2`, Arabic XLM-R sentence encoders and DistilBERT variants.
Other architectures are rejected with an explicit error instead of silently
producing wrong vectors. Quantized checkpoints (bitsandbytes, GPTQ, AWQ and
similar) are rejected before Candle loads them; download the float16/bfloat16
release instead of a 4-bit/8-bit repository. `cortex ai inspect` reads
`config.json` only, so it reports Hugging Face causal and embedding
architectures without loading weights.

`cortex ai generate`, `rag query --generator-model` and `cortex ai serve`
auto-detect Llama/Mistral causal checkpoints from `model_type`. They load the
same checkpoint formats, tokenizer and KV cache, and apply the shared
temperature/top-k/top-p sampler and stop sequences. `cortex ai generate`
accepts repeatable `--stop TEXT`; chat and the HTTP chat endpoint stop on the
control tokens of the selected template. Other generative architectures are
rejected explicitly.

## HTTP server

`cortex ai serve` exposes the loaded model without a hosted dependency. CORS
is disabled by default; pass `--cors-origin https://app.example` (or
`--cors-origin '*'` for local development only) when a browser frontend calls
the API from another origin.

Non-loopback binds require both `--api-key` and TLS. Pass `--tls-cert cert.pem
--tls-key key.pem` to terminate HTTPS directly (TLS 1.2+, rustls, HSTS
enabled). If a trusted reverse proxy terminates TLS, pass `--allow-cleartext`
to acknowledge that the upstream hop is protected. The server refuses to send
bearer keys over cleartext otherwise.

| Route | Method | Auth | Purpose |
|---|---|---|---|
| `/` | GET | public | Self-contained Cortex Chat web UI |
| `/healthz` | GET | public | Liveness, parameter count and uptime |
| `/metrics` | GET | bearer | Prometheus text counters |

`/v1/chat/completions` accepts OpenAI `tools`, `tool_choice`
(`auto`/`none`/`required`/a named function), `parallel_tool_calls`, `stop`,
`stream` and `response_format` (`text`, `json_object`, or `json_schema`).
When tools are supplied, the server adds a JSON tool-calling instruction to
the system prompt, validates the model reply, and returns OpenAI-style
`tool_calls` with `finish_reason: "tool_calls"`. Invalid tool names, duplicate
tools, unknown forced tools and malformed response formats return `400`.
`stream: true` returns `text/event-stream` chunks ending in `data: [DONE]`.
Streaming currently emits the completed answer as one content chunk; token-level
incremental decoding is still pending.
| `/v1/model` | GET | bearer | Model config, vocabulary and parameter count |
| `/v1/tokenize` | POST | bearer | `{"text": "..."}` to token ids |
| `/v1/completions` | POST | bearer | Text completion with sampling options |
| `/v1/chat/completions` | POST | bearer | OpenAI-style chat messages |
| `/v1/embeddings` | POST | bearer | `{"input": "text"}` or `{"input": ["a","b"]}` |
| `/v1/rag` | POST | bearer | Retrieval plus optional generated answer |

`/v1/embeddings` and `/v1/rag` are enabled by `--embedding-model DIR` and
`--rag-index FILE`. The RAG endpoint accepts `question`, `top_k`,
`min_score`, `lexical_weight`, `max_context_chars`, `generate` and
`max_new_tokens`; it returns source citations and, when `generate` is true,
the completion. The same bearer authentication, concurrency limit and timeout
apply. Example:

```bash
cortex ai serve --model model --embedding-model minilm \
  --rag-index corpus.rag --api-key change-me --cors-origin https://app.example
curl -X POST http://127.0.0.1:8080/v1/embeddings \
  -H "Authorization: Bearer change-me" -H "Content-Type: application/json" \
  -d '{"input":["Cairo","Nile"]}'
curl -X POST http://127.0.0.1:8080/v1/rag \
  -H "Authorization: Bearer change-me" -H "Content-Type: application/json" \
  -d '{"question":"capital of Egypt","top_k":2,"generate":true}'
curl -X POST http://127.0.0.1:8080/v1/chat/completions \
  -H "Authorization: Bearer change-me" -H "Content-Type: application/json" \
  -d '{"messages":[{"role":"user","content":"What is Cortex?"}],"max_tokens":64}'
```

Open `http://127.0.0.1:8080/` for a built-in chat UI. It is a single embedded
HTML page with no external assets; it stores an optional API key in
`localStorage` and sends the same bearer header to `/v1/chat/completions`.
This is the reference chatbot firmware: one process, one model, one page.

The server refuses to bind a non-loopback address unless an API key is set
(`--api-key` or `CORTEX_AI_API_KEY`). Requests are capped by `--max-body`,
`--max-prompt`, `--max-new`, `--concurrency` and `--timeout-secs`. The API key
is compared in constant time. TLS termination is built in: `--tls-cert` and
`--tls-key` serve HTTPS directly (rustls, TLS 1.2+, HSTS). There is no rate
limiter, multi-tenant isolation or request queue persistence; add a reverse
proxy when you need those.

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
| `lora.json` | LoRA rank, alpha and target modules |
| `lora.safetensors` | Low-rank adapter weights |
| `quantization.json` | Quantization spec (bits, group size) |
| `model.q4` / `model.q8` | Quantized weight groups with scales |

Checkpoints are ordinary safetensors files. Do not load untrusted checkpoints
into a process that has secrets; the loader validates shapes but does not
sandbox tensor contents. Safetensors checkpoints are memory-mapped; PyTorch
checkpoints are read into memory. Apply a download size cap and run untrusted
repositories in a memory-limited process.

## GPU execution

The default build is CPU-only. CUDA and Metal can move Cortex and Hugging Face
models to the GPU when built with `cuda` or `metal`; select
them with `--device cuda:0`, `--device metal:0` or `CORTEX_DEVICE=auto`.
`cortex ai gpu` runs the portable CubeCL kernels for CUDA, Metal, ROCm/HIP and
WebGPU, including a CPU reference for checksum comparison. See
[`docs/GPU.md`](GPU.md) for build features, the status matrix and limits.

## Where each AI feature lives

| Layer | Contains | Can change without touching |
| --- | --- | --- |
| Language | grammar, values, VM execution | Rust crates |
| Stdlib | `read_bytes`, `ai_load`, `ai_generate`, `matmul`, `softmax` | the parser and the VM |
| Tool | `cortex ai train/finetune/generate/serve`, Hugging Face loading | the language |

A Cortex program can open a model file with `read_bytes(path)` and inspect its
bytes, but it cannot implement a tensor runtime that trains at scale: the
interpreter runs at a few MFLOP/s, while the Rust trainer uses vectorised
native code. Use the stdlib AI builtins or the `cortex ai` tool for training
and inference; use Cortex for orchestration, data preparation and evaluation.

## Limits

- CUDA/Metal model execution is feature-gated and needs the native toolchain.
  ROCm and WebGPU currently cover the portable kernels, not the Candle
  autograd graph.
- No ONNX import or GGUF loading.
- Hugging Face support covers datasets, BERT/XLM-R/DistilBERT embedding
  inference and Llama/Mistral causal inference. `cortex ai hf model` reads
  `config.json` first and refuses an unsupported `model_type` before
  downloading weights.
- RAG is single-process and rebuilds term statistics per query. It supports
  incremental `rag add`, but there is no ANN index, metadata filter or
  distributed vector store.
- Training is single-process, in-memory and has no distributed mode.
- Resume restores weights, not optimizer moments or RNG state.
- The HTTP server has no rate limiting or multi-tenant isolation. It terminates
  TLS itself when given `--tls-cert`/`--tls-key`; otherwise use a reverse proxy
  when it leaves loopback.
- Arabic normalization is orthographic only; it is not morphological analysis.
- The transformer is intentionally compact. It is suitable for small
  domain-specific models and for testing the stack, not for frontier-scale
  pretraining.
- Chat has no safety filter, tool use or agent loop. `chat` and
  `/v1/chat/completions` are local inference surfaces, not a hosted product.
- Hugging Face LoRA/QLoRA and sharded/PyTorch training are not implemented;
  full fine-tuning requires a single `model.safetensors`.
- QLoRA saves memory and disk but is not a fused quantized kernel; matrix
  multiplication still runs on F32 dequantized weights.
- Self-improvement is extractive self-training from local documentation; it is
  not RLHF and can amplify hallucinations.

These limits are product boundaries, not hidden stubs. The next milestones are
ROCm/WebGPU model execution, ONNX/GGUF import, fused quantized kernels,
Hugging Face LoRA, an ANN index and a broader set of Hugging Face generative
architectures.
