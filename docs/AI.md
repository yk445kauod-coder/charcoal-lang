# Cortex AI runtime

`cortex-ai` is the CPU training and inference stack shipped with Cortex 4.0.
It is a library plus the `cortex ai` CLI. It does not download weights, call a
hosted API or hide a mock behind a flag.

## What is implemented

- Byte-level BPE tokenizer trained from a UTF-8 corpus, with
  `<unk>`, `<bos>`, `<eos>` and `<pad>` special tokens.
- Decoder-only transformer: token and positional embeddings, pre-norm
  transformer blocks, causal multi-head self-attention, a ReLU MLP, tied output projection and layer normalization.
- Reverse-mode autograd through Candle, AdamW optimization and next-token
  cross-entropy training.
- Safetensors checkpoints plus a JSON model config and tokenizer.
- Validation split, validation loss/perplexity, gradient clipping, linear
  warmup plus cosine decay, and weight resume from an existing checkpoint.
- Temperature, top-k and top-p sampling with deterministic seeds.
- CLI commands: `train`, `eval`, `generate`, `tokenize` and `inspect`.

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
  --min-lr-ratio 0.1

cortex ai eval --model model corpus.txt --batch 8 --seq-len 64
cortex ai eval --model model corpus.txt --json
cortex ai train corpus.txt --out model --resume --steps 50 --warmup 5
cortex ai inspect --model model
cortex ai inspect --model model --json
cortex ai tokenize --model model "مرحبا بالعالم"
cortex ai generate --model model --max-new 64 --temperature 0.8 "Cortex"
```

`train` reuses `model/tokenizer.json` when it exists. Otherwise it trains a
tokenizer with `--vocab` tokens and writes it next to the checkpoint. The
actual vocabulary size can be smaller than `--vocab` when the corpus does not
contain enough distinct byte pairs; `inspect` reports the actual size.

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
- The transformer is intentionally compact. It is suitable for small
  domain-specific models and for testing the stack, not for frontier-scale
  pretraining.
- Generation is not a chat product. It has no instruction tuning, safety
  filter, tool use or retrieval layer.

These limits are product boundaries, not hidden stubs. The next milestones are
GPU kernels, ONNX/GGUF import, quantization, LoRA fine-tuning and an Arabic
normalization/tokenization layer.
