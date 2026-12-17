//! Cortex-facing wrappers around the AI runtime. Enabled by the `ai` feature so
//! web and embedded builds do not pull in Candle.

use std::path::Path;

use cortex_ai::hf_generate::{HfCausalModel, is_causal_lm};
use cortex_ai::{CortexModel, Device, GenerateOptions, Tensor, Tokenizer, load_tokenizer};
use cortex_vm::{NativeValue, Object, RuntimeError, Value, Vm};

use crate::{text_arg, type_error};

enum LoadedModel {
    Cortex {
        model: Box<CortexModel>,
        tokenizer: Box<Tokenizer>,
    },
    Hf(Box<HfCausalModel>),
}

fn ai_error(vm: &Vm, action: &str, error: impl std::fmt::Display) -> RuntimeError {
    vm.runtime_error(
        "CTX302",
        format!("{action} failed: {error}"),
        format!("فشل {action}"),
    )
}

fn model_arg<'a>(
    vm: &'a Vm,
    args: &[Value],
    index: usize,
    name: &str,
) -> Result<&'a LoadedModel, RuntimeError> {
    let Some(Value::Obj(id)) = args.get(index) else {
        return Err(type_error(vm, &format!("{name} expects a model handle")));
    };
    match vm.heap_get(*id) {
        Object::Native(native) => native
            .downcast_ref::<LoadedModel>()
            .ok_or_else(|| type_error(vm, &format!("{name} expects a model handle"))),
        _ => Err(type_error(vm, &format!("{name} expects a model handle"))),
    }
}

fn integer_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<i64, RuntimeError> {
    match args.get(index) {
        Some(Value::Int(value)) => Ok(*value),
        _ => Err(type_error(vm, &format!("{name} expects an integer"))),
    }
}

fn float_arg(vm: &Vm, args: &[Value], index: usize, name: &str) -> Result<f32, RuntimeError> {
    match args.get(index) {
        Some(Value::Float(value)) => Ok(*value as f32),
        Some(Value::Int(value)) => Ok(*value as f32),
        _ => Err(type_error(vm, &format!("{name} expects a number"))),
    }
}

pub fn load(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let path = text_arg(vm, args, 0, "ai_load")?;
    let dir = Path::new(&path);
    if !dir.is_dir() {
        return Err(vm.runtime_error(
            "CTX302",
            format!("ai_load: checkpoint directory not found: {path}"),
            "مجلد النموذج غير موجود",
        ));
    }
    let model = if is_causal_lm(dir) {
        LoadedModel::Hf(Box::new(
            HfCausalModel::load(dir).map_err(|error| ai_error(vm, "ai_load", error))?,
        ))
    } else {
        let model = CortexModel::load(dir).map_err(|error| ai_error(vm, "ai_load", error))?;
        let tokenizer = load_tokenizer(&dir.join(cortex_ai::TOKENIZER_FILE))
            .map_err(|error| ai_error(vm, "ai_load", error))?;
        LoadedModel::Cortex {
            model: Box::new(model),
            tokenizer: Box::new(tokenizer),
        }
    };
    Ok(vm.alloc_object_value(Object::Native(NativeValue::new("ai_model", model))))
}

pub fn generate(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let prompt = text_arg(vm, args, 1, "ai_generate")?;
    let max_new = integer_arg(vm, args, 2, "ai_generate")?;
    let temperature = float_arg(vm, args, 3, "ai_generate")?;
    let mut options = GenerateOptions {
        max_new_tokens: max_new.max(0) as usize,
        temperature,
        ..GenerateOptions::default()
    };
    if args.get(4).is_some() {
        options.top_k = integer_arg(vm, args, 4, "ai_generate")?.max(0) as usize;
    }
    if args.get(5).is_some() {
        options.top_p = float_arg(vm, args, 5, "ai_generate")?;
    }
    if args.get(6).is_some() {
        options.seed = integer_arg(vm, args, 6, "ai_generate")?.max(0) as u64;
    }
    if args.get(7).is_some() {
        options.repetition_penalty = float_arg(vm, args, 7, "ai_generate")?;
    }
    if args.get(8).is_some() {
        options.no_repeat_ngram = integer_arg(vm, args, 8, "ai_generate")?.max(0) as usize;
    }
    let text = match model_arg(vm, args, 0, "ai_generate")? {
        LoadedModel::Cortex { model, tokenizer } => model
            .generate(tokenizer, &prompt, &options)
            .map_err(|error| ai_error(vm, "ai_generate", error))?,
        LoadedModel::Hf(model) => {
            model
                .generate(&prompt, &options)
                .map_err(|error| ai_error(vm, "ai_generate", error))?
                .text
        }
    };
    Ok(vm.alloc_string(text))
}

pub fn forward(vm: &mut Vm, args: &[Value]) -> Result<Value, RuntimeError> {
    let tokens = match args.get(1) {
        Some(Value::Obj(id)) => match vm.heap_get(*id) {
            Object::List(items) => items.clone(),
            _ => return Err(type_error(vm, "ai_forward expects a list of token ids")),
        },
        _ => return Err(type_error(vm, "ai_forward expects a list of token ids")),
    };
    let ids: Vec<u32> = tokens
        .iter()
        .map(|value| match value {
            Value::Int(id) if *id >= 0 && *id <= u32::MAX as i64 => Ok(*id as u32),
            _ => Err(type_error(
                vm,
                "ai_forward token ids must be non-negative integers",
            )),
        })
        .collect::<Result<_, _>>()?;
    if ids.is_empty() {
        return Err(type_error(vm, "ai_forward expects at least one token id"));
    }
    let logits = match model_arg(vm, args, 0, "ai_forward")? {
        LoadedModel::Cortex { model, .. } => {
            let input = Tensor::from_vec(ids.clone(), (1, ids.len()), &Device::Cpu)
                .map_err(|error| ai_error(vm, "ai_forward", error))?;
            let output = model
                .forward(&input)
                .map_err(|error| ai_error(vm, "ai_forward", error))?;
            output
                .squeeze(0)
                .and_then(|tensor| tensor.narrow(0, ids.len() - 1, 1))
                .and_then(|tensor| tensor.squeeze(0))
                .and_then(|tensor| tensor.to_vec1::<f32>())
                .map_err(|error| ai_error(vm, "ai_forward", error))?
        }
        LoadedModel::Hf(_) => {
            return Err(vm.runtime_error(
                "CTX302",
                "ai_forward is not available for Hugging Face checkpoints",
                "ai_forward غير متاح لنماذج Hugging Face",
            ));
        }
    };
    Ok(vm.alloc_object_value(Object::List(
        logits
            .into_iter()
            .map(|value| Value::Float(f64::from(value)))
            .collect(),
    )))
}
