// SPDX-License-Identifier: MIT
// License-Overlay: NCTO-1.0

//! Content tags from a local `SigLIP` model, which scores how likely each label describes an image.
//! The model runs on the CPU, and nothing about an image leaves the machine.

use std::path::Path;

use candle_core::{D, DType, Device, Tensor};
use candle_nn::VarBuilder;
use candle_transformers::models::siglip;
use image::DynamicImage;
use image::imageops::FilterType;
use tokenizers::{EncodeOptions, Tokenizer};

use crate::engine::error::{Error, Result};

/// The files the model directory holds.
pub const MODEL_FILES: [&str; 3] = ["config.json", "tokenizer.json", "model.safetensors"];

const IMAGE_EDGE: u32 = 224;
const IMAGE_EDGE_USIZE: usize = 224;
/// `SigLIP`'s text tower was trained on prompts padded to 64 tokens with its pad token.
const TEXT_LENGTH: usize = 64;
const PAD_ID: u32 = 1;
const PROMPT: &str = "This is a photo of {}.";

/// Everyday subjects of personal photos and videos.
pub const DEFAULT_LABELS: &[&str] = &[
    "a baby",
    "a child",
    "a group of people",
    "a selfie",
    "a wedding",
    "a birthday party",
    "a dog",
    "a cat",
    "a bird",
    "a horse",
    "food",
    "a cake",
    "a drink",
    "a restaurant",
    "a beach",
    "the ocean",
    "a lake",
    "a river",
    "mountains",
    "a forest",
    "a desert",
    "a field",
    "a park",
    "a garden",
    "flowers",
    "snow",
    "a sunset",
    "the night sky",
    "fireworks",
    "a city street",
    "a building",
    "a church",
    "a museum",
    "a stadium",
    "a concert",
    "a swimming pool",
    "a playground",
    "a kitchen",
    "a living room",
    "a bedroom",
    "a Christmas tree",
    "an airplane",
    "an airport",
    "a car",
    "a train",
    "a boat",
    "a bicycle",
    "hiking",
    "skiing",
    "sports",
    "a painting",
    "a statue",
    "a drawing",
    "a toy",
    "a gift",
    "a document",
    "a receipt",
    "a whiteboard",
    "a screenshot",
    "a computer screen",
    "a book",
    "a map",
    "a sign",
    "a ticket",
    "a menu",
];

pub struct Tagger {
    model: siglip::Model,
    labels: Vec<String>,
    /// One L2-normalized text embedding per label, as rows.
    text: Tensor,
    scale: Tensor,
    bias: Tensor,
    device: Device,
}

impl Tagger {
    /// Loads the model in `dir` and embeds every label; `None` when a model file is missing.
    pub fn load(dir: &Path, labels: &[String]) -> Result<Option<Self>> {
        if MODEL_FILES.iter().any(|file| !dir.join(file).is_file()) {
            return Ok(None);
        }
        let device = Device::Cpu;
        let config: siglip::Config = serde_json::from_str(&read(&dir.join("config.json"))?)?;
        let weights = dir.join("model.safetensors");
        let vb = load_safetensors(&weights, &device).map_err(|e| model_error(&e))?;
        let model = siglip::Model::new(&config, vb.clone()).map_err(|e| model_error(&e))?;
        let scale = vb
            .get(&[1], "logit_scale")
            .map_err(|e| model_error(&e))?
            .exp()
            .map_err(|e| model_error(&e))?;
        let bias = vb.get(&[1], "logit_bias").map_err(|e| model_error(&e))?;
        let tokenizer =
            tokenizers::from_file(dir.join("tokenizer.json")).map_err(|e| model_error(&e))?;
        let ids = token_ids(&tokenizer, &prompts(labels))?;
        let rows = labels.len();
        let input =
            Tensor::from_vec(ids, (rows, TEXT_LENGTH), &device).map_err(|e| model_error(&e))?;
        let text = normalize(
            &model
                .get_text_features(&input)
                .map_err(|e| model_error(&e))?,
        )?;
        Ok(Some(Self {
            model,
            labels: labels.to_vec(),
            text,
            scale,
            bias,
            device,
        }))
    }

    /// Each image's labels under `rule`, most likely first.
    pub fn tag(&self, images: &[DynamicImage], rule: &Rule) -> Result<Vec<Vec<String>>> {
        let rows = self.probabilities(images)?;
        Ok(rows
            .iter()
            .map(|probabilities| select(&self.labels, probabilities, rule))
            .collect())
    }

    /// Each image's probability for each label, in label order.
    pub fn probabilities(&self, images: &[DynamicImage]) -> Result<Vec<Vec<f32>>> {
        if images.is_empty() {
            return Ok(Vec::new());
        }
        let pixels: Vec<f32> = images.iter().flat_map(pixels).collect();
        let edge = IMAGE_EDGE_USIZE;
        let input = Tensor::from_vec(pixels, (images.len(), 3, edge, edge), &self.device)
            .map_err(|e| model_error(&e))?;
        let image = normalize(
            &self
                .model
                .get_image_features(&input)
                .map_err(|e| model_error(&e))?,
        )?;
        let logits = image
            .matmul(&self.text.t().map_err(|e| model_error(&e))?)
            .and_then(|l| l.broadcast_mul(&self.scale))
            .and_then(|l| l.broadcast_add(&self.bias))
            .and_then(|l| candle_nn::ops::sigmoid(&l))
            .map_err(|e| model_error(&e))?;
        logits.to_vec2().map_err(|e| model_error(&e))
    }
}

fn read(path: &Path) -> Result<String> {
    std::fs::read_to_string(path).map_err(|source| Error::Read {
        path: path.to_owned(),
        source,
    })
}

fn load_safetensors(path: &Path, device: &Device) -> candle_core::Result<VarBuilder<'static>> {
    let tensors = candle_core::safetensors::load(path, device)?;
    Ok(VarBuilder::from_tensors(tensors, DType::F32, device))
}

fn normalize(features: &Tensor) -> Result<Tensor> {
    features
        .sqr()
        .and_then(|s| s.sum_keepdim(D::Minus1))
        .and_then(|s| s.sqrt())
        .and_then(|norm| features.broadcast_div(&norm))
        .map_err(|e| model_error(&e))
}

fn model_error(error: &dyn std::fmt::Display) -> Error {
    Error::Tool {
        tool: "SigLIP".into(),
        detail: error.to_string(),
    }
}

/// The prompt for each label.
pub fn prompts(labels: &[String]) -> Vec<String> {
    labels
        .iter()
        .map(|label| PROMPT.replace("{}", label))
        .collect()
}

/// Each prompt's token ids, cut or padded to `TEXT_LENGTH`, concatenated.
fn token_ids(tokenizer: &Tokenizer, prompts: &[String]) -> Result<Vec<u32>> {
    let encodings = tokenizer
        .encode(prompts.to_vec(), &EncodeOptions::default())
        .wait()
        .map_err(|e| model_error(&e))?;
    Ok(encodings
        .iter()
        .flat_map(|encoding| pad(encoding.ids()))
        .collect())
}

fn pad(ids: &[u32]) -> Vec<u32> {
    let mut padded: Vec<u32> = ids.iter().copied().take(TEXT_LENGTH).collect();
    padded.resize(TEXT_LENGTH, PAD_ID);
    padded
}

/// The image resized to 224 by 224 with bicubic filtering, as channel-first values scaled to the
/// range −1 to 1, which is `SigLIP`'s normalization with mean 0.5 and deviation 0.5.
pub fn pixels(image: &DynamicImage) -> Vec<f32> {
    let rgb = image
        .resize_exact(IMAGE_EDGE, IMAGE_EDGE, FilterType::CatmullRom)
        .to_rgb8();
    let mut values = Vec::with_capacity(rgb.len());
    for channel in 0..3 {
        values.extend(
            rgb.pixels()
                .map(|pixel| f32::from(pixel.0[channel]) / 127.5 - 1.0),
        );
    }
    values
}

/// Which labels an image keeps. `SigLIP`'s probabilities for short prompts are small, about 0.002
/// to 0.2 for a correct label, so a label must pass both an absolute floor and a share of the
/// image's best label.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rule {
    pub min_probability: f32,
    /// The fraction of the best label's probability a label needs.
    pub relative: f32,
    pub max: usize,
}

/// The labels `rule` keeps, most likely first.
pub fn select(labels: &[String], probabilities: &[f32], rule: &Rule) -> Vec<String> {
    let best = probabilities.iter().copied().fold(0.0_f32, f32::max);
    let floor = rule.min_probability.max(best * rule.relative);
    let mut scored: Vec<(f32, &String)> = probabilities
        .iter()
        .copied()
        .zip(labels)
        .filter(|(probability, _)| *probability >= floor)
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    scored
        .into_iter()
        .take(rule.max)
        .map(|(_, label)| label.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use image::{Rgb, RgbImage};

    use super::*;

    #[test]
    fn labels_pass_the_floor_and_the_share_of_the_best_label_up_to_the_maximum() {
        let labels: Vec<String> = ["a dog", "a beach", "a cat", "snow"]
            .map(String::from)
            .to_vec();
        let rule = Rule {
            min_probability: 0.001,
            relative: 0.2,
            max: 5,
        };
        let cases = [
            (
                vec![0.0030, 0.0021, 0.0008, 0.0005],
                rule,
                vec!["a dog", "a beach"],
            ),
            (
                vec![0.0030, 0.0021, 0.0008, 0.0005],
                Rule {
                    min_probability: 0.0005,
                    ..rule
                },
                vec!["a dog", "a beach", "a cat"],
            ),
            (
                vec![0.0030, 0.0021, 0.0008, 0.0005],
                Rule { max: 1, ..rule },
                vec!["a dog"],
            ),
            (vec![0.0211, 0.0, 0.0, 0.0], rule, vec!["a dog"]),
            (vec![0.0001, 0.0001, 0.0, 0.0], rule, vec![]),
            (vec![0.0, 0.0, 0.0, 0.0], rule, vec![]),
        ];
        for (probabilities, rule, expected) in cases {
            assert_eq!(select(&labels, &probabilities, &rule), expected);
        }
    }

    #[test]
    fn pixels_are_channel_first_and_scaled_to_minus_one_through_one() {
        let image = DynamicImage::ImageRgb8(RgbImage::from_pixel(10, 20, Rgb([0, 255, 51])));
        let values = pixels(&image);
        let plane = 224 * 224;
        assert_eq!(values.len(), 3 * plane);
        assert_eq!(
            (values[0], values[plane], values[2 * plane]),
            (-1.0, 1.0, -0.6)
        );
    }

    #[test]
    fn prompts_name_each_label_and_ids_pad_to_the_text_length() {
        assert_eq!(prompts(&["a dog".into()]), ["This is a photo of a dog."]);
        assert_eq!(pad(&[5, 6]).len(), TEXT_LENGTH);
        assert_eq!(pad(&[5, 6])[..3], [5, 6, PAD_ID]);
        assert_eq!(pad(&[7; 100]), vec![7; TEXT_LENGTH]);
    }
}
