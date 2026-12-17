# Cortex for AI and Machine Learning

Cortex is a beginner-friendly language with a small, readable syntax. Its
standard library and packages cover vectors, linear models, nearest neighbours,
model metrics, NLP helpers, matrices, statistics and probability. Everything is
pure Cortex: no Python, NumPy or external runtime is required.

## Set up a project

```bash
cortex new ml
cd ml
cortex pkg install ai_vector ai_linear ai_knn ai_metrics ai_nlp
cortex run
```

`cortex pkg install` copies each package into `packages/` and records it in
`cortex.toml`. Imports are resolved when you run the project
(`cortex run` or `cortex run main.cortex`).

## Vectors: `ai_vector`

```cortex
use ai_vector

show ai_vector_dot([1, 2, 3], [4, 5, 6])        # 32
show ai_vector_norm([3, 4])                      # 5
show ai_vector_cosine([1, 2, 3], [1, 2, 3])      # 1
show ai_vector_softmax([1, 2, 3])                # ~[0.09, 0.24, 0.67]
show ai_vector_argmax([1, 9, 3])                 # 1
```

## Linear regression: `ai_linear`

```cortex
use ai_linear

xs = [1, 2, 3, 4, 5]
ys = [3, 5, 7, 9, 11]              # y = 2x + 1
model = ai_linear_fit(xs, ys)      # [slope, intercept]
show model                         # [2, 1]
show ai_linear_predict(model, 10)  # 21
show ai_linear_r2(model, xs, ys)   # 1
trained = ai_linear_train(xs, ys, 0.01, 2000)
show trained
```

`ai_linear_fit` is the closed-form least-squares solution;
`ai_linear_train` is gradient descent for larger data.

## k-nearest neighbours: `ai_knn`

```cortex
use ai_knn

train_x = [[0, 0], [1, 0], [0, 1], [10, 10], [11, 10], [10, 11]]
train_y = ["red", "red", "red", "blue", "blue", "blue"]
show ai_knn_classify(train_x, train_y, [0.2, 0.1], 3)   # red
show ai_knn_classify(train_x, train_y, [10.5, 9.8], 3)  # blue
show ai_knn_accuracy(train_x, train_y, train_x, train_y, 1)  # 1
```

## Metrics: `ai_metrics`

```cortex
use ai_metrics

predicted = [1, 0, 1, 1]
actual = [1, 0, 0, 1]
show ai_metrics_accuracy(predicted, actual)      # 0.75
show ai_metrics_precision(predicted, actual, 1)
show ai_metrics_recall(predicted, actual, 1)
show ai_metrics_f1(predicted, actual, 1)
show ai_metrics_confusion(predicted, actual, 1)
```

## Text: `ai_nlp`

```cortex
use ai_nlp

show ai_nlp_tokenize("The Cat the")             # [the, cat, the]
show ai_nlp_most_common("the cat the dog the")  # the
show ai_nlp_cosine_texts("a b c", "a b c")      # 1
show ai_nlp_jaccard("a b", "a b c")             # ~0.67
```

## Matrices

```cortex
use matrix_basic

a = [[1, 2], [3, 4]]
b = [[5, 6], [7, 8]]
show matrix_basic_multiply(a, b)   # [[19, 22], [43, 50]]
show matrix_basic_transpose(a)     # [[1, 3], [2, 4]]
show matrix_basic_identity(2)      # [[1, 0], [0, 1]]
```

`matrix_stats` adds `sum`, `mean`, `row_sums`, `col_sums` and `trace`.
`matrix_transform` adds `rotation`, `scaling`, `translation` and `apply`.

```cortex
use matrix_stats
use matrix_transform

m = [[1, 2], [3, 4]]
show matrix_stats_trace(m)          # 5
show matrix_stats_row_sums(m)       # [3, 7]
show matrix_transform_rotation(90)  # [[0, -1], [1, 0]]
show matrix_transform_apply([[2, 0], [0, 3]], [1, 2])  # [[2], [6]]
```

## Statistics

`stats_basic` gives `mean`, `median`, `variance`, `stddev`, `normalize` and
`zscore`. `stats_correlation` adds `covariance`, `pearson`, `spearman` and
`ranks`; `stats_moving` adds `sma` and `ema`; `stats_outlier` adds `quartiles`,
`iqr_bounds`, `outliers` and `zscore_outliers`.

```cortex
use stats_correlation
use stats_moving
use stats_outlier

show stats_correlation_pearson([1, 2, 3], [2, 4, 6])  # 1
show stats_moving_sma([1, 2, 3, 4, 5], 3)            # [2, 3, 4]
show stats_outlier_outliers([1, 2, 3, 4, 100])       # [100]
```

## Probability

`probability_basic` gives factorials, permutations, combinations, binomial
probabilities, expectation, Bayes and odds. `probability_dist` adds
`normal_cdf`, `binomial_pmf` and `binomial_cdf`; `probability_sampling` adds
`shuffle`, `sample` and `weighted_choice`; `probability_odds` adds `from_odds`
and `log_odds`.

```cortex
use probability_basic
use probability_dist
use probability_odds

show probability_basic_expected([1, 2], [0.5, 0.5])  # 1.5
show probability_dist_normal_cdf(1.96, 0, 1)         # ~0.975
show probability_dist_binomial_pmf(4, 2, 0.5)        # 0.375
show probability_odds_from_odds(3)                   # 0.75
```

## Runnable examples

Two self-contained programs run without installing packages:

```bash
cortex run examples/ml_linear.cortex
cortex run examples/ml_knn.cortex
```

`examples/ml_linear.cortex` fits `y = 2x + 1` and prints the slope, intercept,
MSE and a prediction. `examples/ml_knn.cortex` classifies 2-D points as red or
blue with a majority vote.

## Using a trained checkpoint from Cortex

The `cortex` CLI builds `cortex-std` with the `ai` feature, so a Cortex program
can load the same checkpoint that `cortex ai train` writes:

```cortex
set model to ai_load("model")
set text to ai_generate(model, "Cairo", 32, 0.8, 40, 0.95, 42, 1.1, 3)
show text
set logits to ai_forward(model, [1, 2, 3])
show len(logits)
```

`ai_generate` arguments after `temperature` are optional: `top_k`, `top_p`,
`seed`, `repetition_penalty` and `no_repeat_ngram`. Hugging Face causal-LM
directories are supported for `ai_load` and `ai_generate`; `ai_forward` is
limited to Cortex checkpoints. See
[`examples/ai/generate.cortex`](../examples/ai/generate.cortex).

## Async model calls

Cortex has a cooperative async scheduler. `async func` returns a future;
`await` suspends until it is ready; `pending()` never completes by itself and
`cancel(future)` stops a task (and the future it was waiting on).

```cortex
use ai_nlp

async func score text {
  return ai_nlp_cosine_texts(text, "cortex machine learning")
}

async func main_score {
  return await score("machine learning with cortex")
}

show await main_score()
```

Rejected async work is reported as `CTX307` if it is never awaited; a cancelled
future raises `CTX308`; a set of tasks that cannot make progress raises
`CTX309`. See `docs/LANGUAGE_SPECIFICATION.md` for the full rules.

## Limits and safety

- The VM enforces a 64 MiB heap cap (`CTX310`) and a 1,000-frame call-depth
  guard (`CTX312` stack overflow). Execution has no instruction budget; use
  `--timeout` for a wall-clock cap.
- Package installs verify checksums and, when `trusted_keys` is configured,
  Ed25519 signatures. See `docs/PACKAGE_REGISTRY.md`.
