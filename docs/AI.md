# Cortex AI runtime

`cortex-ai` is the CPU training and inference stack shipped with Cortex 4.0.
It is a library plus the `cortex ai` CLI. It does not download weights, call a
hosted API or hide a mock behind a flag.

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
- CLI commands: `train`, `eval`, `serve`, `generate`, `tokenize` and `inspect`.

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
```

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

Checkpoints are ordinary safetensors files. Do not load untrusted checkpoints
into a process that has secrets; the loader validates shapes but does not
sandbox tensor contents.

## Limits

- CPU only. There are no CUDA, Metal, ROCm or WebGPU kernels.
- No ONNX import, GGUF loading, quantization, LoRA or fine-tuning of external
  checkpoints.
- Training is single-process, in-memory and has no distributed mode.
- Resume restores weights, not optimizer moments or RNG state.
- The HTTP server has no TLS, rate limiting or multi-tenant isolation; use a
  reverse proxy when it leaves loopback.
- Arabic normalization is orthographic only; it is not morphological analysis.
- The transformer is intentionally compact. It is suitable for small
  domain-specific models and for testing the stack, not for frontier-scale
  pretraining.
- Generation is not a chat product. It has no instruction tuning, safety
  filter, tool use or retrieval layer.

These limits are product boundaries, not hidden stubs. The next milestones are
GPU kernels, ONNX/GGUF import, quantization, LoRA fine-tuning and an Arabic
normalization/tokenization layer.
