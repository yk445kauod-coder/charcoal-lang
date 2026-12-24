# GPU compute

Cortex has two GPU paths:

1. **Model execution** through Candle. CUDA and Metal move the Cortex
   transformer, embeddings and Hugging Face adapters to the GPU when the
   corresponding feature is compiled. The default build stays CPU-only.
2. **Portable kernels** through CubeCL in `cortex-gpu`. One Rust kernel source
   is lowered to CUDA, HIP, Metal or WGSL. These kernels cover vector addition,
   dense matmul, softmax, layer normalization and RMS normalization.

The portable kernels are also the validation path for hardware that Candle
does not expose (ROCm/HIP and WebGPU). They are not a drop-in replacement for
the Candle autograd graph yet; `cortex ai train` and `cortex ai finetune` use
Candle on CUDA/Metal.

## Cortex-level matmul

Cortex programs can call `matmul(a, b, rows, inner, columns)` on flat row-major
lists. It uses the same CPU reference kernel as `cortex ai gpu --device cpu`;
the reference kernel is vectorised and reaches the 512×512-under-200 ms target
in release builds. Tensors are boxed with `f64` storage, and there is no numeric-loop JIT,
so generic element-wise Cortex loops keep normal VM overhead. Use `matmul` for
the inner matrix products in in-language training and inference.

## Build features

| Feature | Backend | Notes |
|---|---|---|
| `cuda` | NVIDIA CUDA | Requires the CUDA toolkit and driver. |
| `metal` | Apple Metal | macOS only. |
| `gpu-cuda` | CUDA portable kernels | Requires the CUDA driver. |
| `gpu-metal` | Metal portable kernels | Uses wgpu's Metal backend. |
| `gpu-rocm` | AMD ROCm/HIP | Linux only. Requires ROCm. |
| `gpu-webgpu` | WebGPU/WGSL | Uses wgpu; browser WebGPU on wasm, native wgpu elsewhere. |

Examples:

```bash
# Full model acceleration with Candle
cargo build -p cortex-cli --release --features cuda
cargo build -p cortex-cli --release --features metal

# Portable kernel backend
cargo build -p cortex-cli --release --features gpu-cuda
cargo build -p cortex-cli --release --features gpu-rocm
cargo build -p cortex-cli --release --features gpu-metal
cargo build -p cortex-cli --release --features gpu-webgpu
```

## Selecting a device

Model commands accept `--device` (or `CORTEX_DEVICE`):

```bash
cortex ai train corpus.txt --out model --device cuda:0
cortex ai finetune --model model corpus.txt --device metal:0
cortex ai eval --model model corpus.txt --device auto
cortex ai generate --model model "Cairo" --device cuda
cortex ai embed --model embedding "نص" --device auto
```

`auto` tries CUDA, then Metal, then CPU. A request for a backend that was not
compiled fails with the exact build feature to enable; it never silently falls
back to CPU.

## Kernel smoke test and benchmark

```bash
cortex ai gpu --list
cortex ai gpu --device cpu --size 64
cortex ai gpu --device cuda:0 --size 256 --json
cortex ai gpu --device rocm:0 --size 256
cortex ai gpu --device webgpu:0 --size 64
```

The command runs every kernel and prints checksums plus wall-clock time. The
CPU path uses the reference implementation in `cortex-gpu/src/reference.rs`.
Compare a GPU checksum with `--device cpu` on the same size.

## Status matrix

| Backend | Portable kernels | Candle model execution |
|---|---|---|
| CPU | yes | yes, default |
| CUDA | yes | yes, feature `cuda` |
| Metal | yes | yes, feature `metal` |
| ROCm/HIP | yes | no; Candle has no HIP backend |
| WebGPU | yes | no; Candle has no WebGPU backend |

## Design

- `crates/cortex-gpu/src/kernels.rs` contains the CubeCL kernels.
- `crates/cortex-gpu/src/reference.rs` contains CPU references used by tests.
- `crates/cortex-gpu/src/lib.rs` selects the runtime and compares results.
- `crates/cortex-ai/src/device.rs` parses `--device` and resolves Candle
  devices.

The portable kernels use one thread per output element for element-wise work,
one cube per row for normalization/softmax, and one cube per output cell for
the naive matmul. This is a correctness-first baseline. The next step is
tiling and tensor-core paths through CubeCL's matmul components.

## Limits

- CI has no GPU runner. Kernel code is compiled in feature jobs where the
  toolchain exists, but hardware execution must be verified by the user.
- The CUDA/Metal Candle features require their native toolchains and cannot be
  built on a CPU-only CI image.
- WebGPU in a native build uses wgpu's platform backend; true browser WebGPU
  requires a wasm target.
- ROCm and WebGPU do not accelerate `cortex ai train` yet because the Candle
  graph is not connected to those runtimes.
