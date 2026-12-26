use std::path::PathBuf;

use bitstem_core::audio_io::{decode_to_stereo_44k, export_stem, ExportFormat};
use bitstem_core::model::{download_model, inspect_model, require_model_path};
use bitstem_core::separator::StemSeparator;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("model-status") => {
            let status = inspect_model();
            println!("{}", serde_json::to_string_pretty(&status)?);
        }
        Some("download-model") => {
            let path = download_model(|done, total| {
                let pct = (done as f64 / total.max(1) as f64) * 100.0;
                eprint!("\rDownloading SCNet model: {pct:5.1}% ({done}/{total} bytes)");
            })
            .await?;
            eprintln!("\nReady at {}", path.display());
        }
        Some("separate") => {
            let input = args
                .get(2)
                .map(PathBuf::from)
                .ok_or("Usage: bitstem_cli separate <audio-file> [--out <dir>]")?;
            let out_dir = args
                .windows(2)
                .find(|w| w[0] == "--out")
                .map(|w| PathBuf::from(&w[1]))
                .unwrap_or_else(|| PathBuf::from("./output"));

            let model_path = require_model_path()?;
            let audio = decode_to_stereo_44k(&input)?;
            let mut separator = StemSeparator::load(&model_path, 4)?;
            let stems = separator.separate_track(&audio, |p| {
                eprint!("\rSeparating: {:5.1}%", p * 100.0);
            })?;
            eprintln!();

            export_stem(
                &stems.vocals,
                &out_dir.join("vocals.wav"),
                ExportFormat::Wav16,
            )?;
            export_stem(
                &stems.instrumental(),
                &out_dir.join("instrumental.wav"),
                ExportFormat::Wav16,
            )?;
            export_stem(
                &stems.drums,
                &out_dir.join("drums.wav"),
                ExportFormat::Wav16,
            )?;
            export_stem(&stems.bass, &out_dir.join("bass.wav"), ExportFormat::Wav16)?;
            export_stem(
                &stems.other,
                &out_dir.join("other.wav"),
                ExportFormat::Wav16,
            )?;
            println!("Saved stems to {}", out_dir.display());
        }
        _ => {
            println!("BitStem CLI v0.1.0");
            println!("Usage:");
            println!("  bitstem_cli model-status");
            println!("  bitstem_cli download-model");
            println!("  bitstem_cli separate <audio-file> [--out <dir>]");
        }
    }
    Ok(())
}
