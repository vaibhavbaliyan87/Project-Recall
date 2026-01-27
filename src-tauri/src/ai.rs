use anyhow::{Error as E, Result};
use candle_core::Device;
use candle_core::quantized::gguf_file;
use candle_transformers::models::quantized_llama as model;
use model::ModelWeights;
use tokenizers::Tokenizer;
use std::path::PathBuf;

#[allow(dead_code)]
pub struct LocalAI {
    model: ModelWeights,
    tokenizer: Tokenizer,
    device: Device,
}

impl LocalAI {
    pub fn load(model_path: PathBuf) -> Result<Self> {
        println!("Loading AI Brain from: {:?}", model_path);
        let device = Device::Cpu;
        println!("Using CPU for inference");

        let tokenizer_path = model_path.parent().unwrap().join("tokenizer.json");
        if !tokenizer_path.exists() {
            return Err(E::msg(format!("Missing tokenizer.json at {:?}", tokenizer_path)));
        }
        let tokenizer = Tokenizer::from_file(tokenizer_path).map_err(E::msg)?;

        let mut file = std::fs::File::open(&model_path)?;
        let content = gguf_file::Content::read(&mut file)?;
        let model = ModelWeights::from_gguf(content, &mut file, &device)?;

        println!("Brain Loaded Successfully!");
        Ok(Self { model, tokenizer, device })
    }
}