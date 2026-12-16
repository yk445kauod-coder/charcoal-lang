# Cortex AI pipeline: data, training, RAG, chat and API

This is the end-to-end path from a Hugging Face dataset or open checkpoint to
a local chat service. Every step is a `cortex` command; no Python, notebook
kernel or other language is required for data preparation, training,
tokenization, retrieval or serving.

## 1. Get data from Hugging Face

```bash
export HF_TOKEN=...            # optional for public datasets
cortex ai hf splits Salesforce/wikitext --json
cortex ai hf dataset Salesforce/wikitext \
  --config wikitext-2-raw-v1 --split train \
  --limit 20000 --format text --out corpus.jsonl
```

`--format text` writes one JSON object per row with a `text` field. Use
`--format pairs --query-column ... --positive-column ...` for embedding
training pairs. Downloads are bounded by the CLI and written atomically.

## 2. Train or fine-tune

Train from scratch when you have enough text:

```bash
cortex ai train corpus.jsonl --out model \
  --vocab 4096 --hidden 256 --layers 4 --heads 4 --ffn 1024 \
  --max-seq 256 --steps 2000 --batch 8 --seq-len 128 --lr 0.0003
```

Fine-tune an existing Cortex checkpoint with LoRA, QLoRA or full weights:

```bash
cortex ai finetune chat.jsonl --model model --out tuned \
  --format chat --steps 300 --lora-rank 8 --lora-alpha 16
cortex ai finetune chat.jsonl --model model --out tuned-q4 \
  --format chat --steps 300 --qlora-bits 4
cortex ai finetune corpus.txt --model model --out full --full --steps 100
```

Fine-tune a single-file Hugging Face Llama/Mistral checkpoint with `--full`:

```bash
cortex ai hf model HuggingFaceTB/SmolLM2-135M --out smollm
cortex ai finetune chat.jsonl --model smollm --out smollm-ft --format chat --full --steps 50
```

Hugging Face BF16/F16 weights are materialized as F32 for training. Sharded
and PyTorch checkpoints are inference-only. Hugging Face LoRA/QLoRA is not
implemented.

## 3. Quantize

```bash
cortex ai quantize --model tuned --out tuned-q8 --bits 8
cortex ai inspect --model tuned-q8 --json
```

4-bit and 8-bit are weight-only groups with per-group scales. This reduces
memory and disk; it is not a fused quantized matmul kernel.

## 4. Build a RAG index

```bash
cortex ai hf model sentence-transformers/all-MiniLM-L6-v2 --out minilm
cortex ai rag index docs/ --embedding-model minilm --out corpus.rag --json
cortex ai rag add more-docs/ --index corpus.rag --embedding-model minilm
cortex ai rag search --index corpus.rag --embedding-model minilm \
  "What is Cortex?" --top-k 4 --json
```

Indexing embeds each chunk with the bi-encoder; retrieval combines cosine
similarity with BM25 term statistics. A local index is portable across
machines with the same embedding model.

## 5. Chat

```bash
cortex ai chat --model tuned --embedding-model minilm --rag-index corpus.rag
```

The chat loop detects ChatML for instruct tokenizers, keeps a short history,
trims control tokens, and in `--json` mode prints the answer plus sources.
Without `--rag-index` it is an ordinary local chat model.

## 6. Self-improvement

```bash
cortex ai self-improve docs/ --model tuned --out improved \
  --steps 20 --lora-rank 8 --iterations 2 --max-examples 200
```

The builder extracts passages from local documentation and creates
instruction/response pairs, then runs the normal fine-tuning path. It is
extractive self-training, not RLHF; review the result before replacing a
checkpoint.

## 7. Serve the chatbot firmware and API

```bash
CORTEX_AI_API_KEY=change-me cortex ai serve --model tuned \
  --embedding-model minilm --rag-index corpus.rag --bind 0.0.0.0:8080
```

Open `http://HOST:8080/` for the built-in chat page. The API is
OpenAI-compatible for chat:

```bash
curl http://127.0.0.1:8080/v1/chat/completions \
  -H "Authorization: Bearer change-me" \
  -H "Content-Type: application/json" \
  -d '{"messages":[{"role":"user","content":"What is Cortex?"}],"max_tokens":128}'
```

Other routes: `/v1/completions`, `/v1/embeddings`, `/v1/rag`, `/v1/tokenize`,
`/v1/model`, `/metrics`, `/healthz`. The server refuses a non-loopback bind
without an API key. Put TLS and rate limiting in a reverse proxy.

## Hardware

All kernels are CPU. A 135M-parameter SmolLM2 checkpoint fine-tunes on a
4-core, 15 GiB machine; full fine-tuning a 7B model needs a GPU and is not
supported by the current kernels. Use a remote GPU VM or Colab only as a
host for the same `cortex` commands; the data and training code remain Cortex.
