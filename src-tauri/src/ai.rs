use anyhow::{Error as E, Result};
use candle_core::{DType, Device, Tensor};
use candle_core::quantized::gguf_file;
use candle_transformers::models::quantized_llama as model;
use model::ModelWeights;
use tokenizers::Tokenizer;
use std::path::PathBuf;
use std::io::Write;

const MAX_TOKENS: usize = 512;

const MAX_HISTORY: usize = 6;

const EOS_TOKEN: u32 = 128001;

const EOT_TOKEN: u32 = 128009;

#[derive(Clone)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

pub struct LocalAI {
    model: ModelWeights,
    tokenizer: Tokenizer,
    device: Device,
    history: Vec<ChatMessage>,
}

impl LocalAI {
    pub fn load(model_path: PathBuf) -> Result<Self> {
        println!("Loading AI Model from: {:?}", model_path);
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

        println!("Model Loaded Successfully!");
        Ok(Self { model, tokenizer, device, history: Vec::new() })
    }

    fn build_prompt(&self, new_message: &str) -> String {
        let mut prompt = String::from(
            "<|begin_of_text|><|start_header_id|>system<|end_header_id|>\n\n\
            You are a knowledgeable assistant with access to the user's screen history. \
            Provide detailed, informative answers. When screen history context is provided, \
            analyze it thoroughly and give comprehensive responses. Include specific details, \
            dates, and facts from the context when relevant.<|eot_id|>"
        );

        for msg in &self.history {
            prompt.push_str(&format!(
                "<|start_header_id|>{}<|end_header_id|>\n\n{}<|eot_id|>",
                msg.role, msg.content
            ));
        }

        prompt.push_str(&format!(
            "<|start_header_id|>user<|end_header_id|>\n\n{}<|eot_id|>\
            <|start_header_id|>assistant<|end_header_id|>\n\n",
            new_message
        ));

        prompt
    }

    pub fn generate_response<F>(&mut self, prompt: &str, mut on_token: F) -> Result<String>
    where F: FnMut(String) -> ()
    {
        let user_prompt = prompt.to_string();
        let templated_prompt = self.build_prompt(prompt);

        let tokens = self.tokenizer.encode(templated_prompt.as_str(), true).map_err(E::msg)?;
        let mut tokens = tokens.get_ids().to_vec();
        let prompt_len = tokens.len();

        let mut generated_tokens: Vec<u32> = Vec::new();
        let mut last_output_len = 0;
        println!("Thinking...");

        for _index in 0..MAX_TOKENS {
            let context_size = if tokens.len() > prompt_len { 1 } else { tokens.len() };
            let start_pos = tokens.len().saturating_sub(context_size);
            let input_tokens = &tokens[start_pos..];
            let input = Tensor::new(input_tokens, &self.device)?.unsqueeze(0)?;

            let logits = self.model.forward(&input, start_pos)?;
            let logits = logits.squeeze(0)?.squeeze(0)?.to_dtype(DType::F32)?;

            let next_token = self.sample(&logits)?;

            if next_token == EOS_TOKEN || next_token == EOT_TOKEN {
                break;
            }

            tokens.push(next_token);
            generated_tokens.push(next_token);

            let generated_text = self.tokenizer.decode(&generated_tokens, true).unwrap_or_default();

            if generated_text.contains("<|eot_id|>")
                || generated_text.contains("<|start_header_id|>")
                || generated_text.contains("<|end_header_id|>")
                || generated_text.contains("<|end_of_text|>")
            {
                let clean_response = if let Some(pos) = generated_text.find("<|") {
                    generated_text[..pos].to_string()
                } else {
                    generated_text.clone()
                };

                if clean_response.len() > last_output_len {
                    let new_text = &clean_response[last_output_len..];
                    print!("{}", new_text);
                    std::io::stdout().flush()?;
                    on_token(new_text.to_string());
                }

                self.add_to_history(&user_prompt, &clean_response);
                println!("\nDone.");
                return Ok(clean_response.trim().to_string());
            }

            if generated_text.len() > last_output_len {
                let new_text = &generated_text[last_output_len..];
                if !new_text.contains('<') {
                    print!("{}", new_text);
                    std::io::stdout().flush()?;
                    on_token(new_text.to_string());
                    last_output_len = generated_text.len();
                }
            }
        }

        let final_text = self.tokenizer.decode(&generated_tokens, true).unwrap_or_default();
        let clean_response = if let Some(pos) = final_text.find("<|") {
            final_text[..pos].to_string()
        } else {
            final_text
        };

        if clean_response.len() > last_output_len {
            let new_text = &clean_response[last_output_len..];
            print!("{}", new_text);
            std::io::stdout().flush()?;
            on_token(new_text.to_string());
        }

        self.add_to_history(&user_prompt, &clean_response);
        println!("\nDone (max tokens).");
        Ok(clean_response.trim().to_string())
    }

    fn add_to_history(&mut self, user_msg: &str, assistant_msg: &str) {
        self.history.push(ChatMessage {
            role: "user".to_string(),
            content: user_msg.to_string(),
        });
        self.history.push(ChatMessage {
            role: "assistant".to_string(),
            content: assistant_msg.trim().to_string(),
        });

        while self.history.len() > MAX_HISTORY {
            self.history.remove(0);
        }

        println!("History: {} messages", self.history.len());
    }

    fn sample(&self, logits: &Tensor) -> Result<u32> {
        let logits_v: Vec<f32> = logits.to_vec1()?;
        let next_token = logits_v.iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.total_cmp(b))
            .map(|(index, _)| index as u32)
            .unwrap();
        Ok(next_token)
    }
}