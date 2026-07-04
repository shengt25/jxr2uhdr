use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use clap::Parser;
use jxr2uhdr::{decode, encode};
use log::{info, warn};

#[derive(Parser, Debug)]
#[command(
    name = "jxr2uhdr",
    version = "0.1",
    about = "Convert JXR HDR images to Ultra HDR JPEGs"
)]
struct Cli {
    /// Input JXR file path(s) or director(ies). Directories are scanned
    /// one level deep for .jxr files (non-recursive).
    #[arg(short, long, num_args = 1..)]
    input: Vec<String>,

    /// Output file path (single file input) or output directory (multiple
    /// inputs or directory input). Defaults to the same directory as each
    /// input file.
    #[arg(short, long)]
    output: Option<String>,

    /// Quality of the output base JPEG (0-100)
    #[arg(short, long, default_value_t = 90)]
    quality: u8,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    env_logger::Builder::new()
        .filter_level(log::LevelFilter::Info)
        .parse_default_env()
        .init();

    let files = collect_input_files(&cli.input)?;

    if files.is_empty() {
        bail!("No .jxr files found in the given input(s)");
    }

    let out_dir = cli.output.as_ref().map(PathBuf::from);

    if files.len() == 1 && out_dir.as_ref().map(|p| !p.is_dir()).unwrap_or(true) {
        let input = &files[0];
        let output = match &out_dir {
            Some(p) => p.clone(),
            None => default_output_path(input)?,
        };
        convert(input, &output, cli.quality)?;
    } else {
        let out_dir = match out_dir {
            Some(p) => {
                std::fs::create_dir_all(&p)
                    .with_context(|| format!("Failed to create output directory: {}", p.display()))?;
                p
            }
            None => PathBuf::new(),
        };

        let total = files.len();
        for (i, input) in files.iter().enumerate() {
            let output = if out_dir == PathBuf::new() {
                default_output_path(input)?
            } else {
                let stem = input
                    .file_stem()
                    .with_context(|| format!("Invalid input path: {}", input.display()))?;
                out_dir.join(stem).with_extension("jpg")
            };
            info!("[{}/{}] Converting {}...", i + 1, total, input.display());
            convert(input, &output, cli.quality)?;
        }
    }

    Ok(())
}

/// Expand input arguments into a flat list of `.jxr` file paths.
/// Directories are scanned one level deep (non-recursive).
fn collect_input_files(inputs: &[String]) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();

    for input in inputs {
        let p = PathBuf::from(input);
        if p.is_dir() {
            let mut found = false;
            for entry in std::fs::read_dir(&p)
                .with_context(|| format!("Failed to read directory: {}", p.display()))?
            {
                let entry = entry.with_context(|| format!("Failed to read entry in {}", p.display()))?;
                let path = entry.path();
                if path.is_file() && path.extension().and_then(|e| e.to_str()) == Some("jxr") {
                    files.push(path);
                    found = true;
                }
            }
            if !found {
                warn!("No .jxr files found in directory: {}", p.display());
            }
        } else if p.is_file() {
            if p.extension().and_then(|e| e.to_str()) != Some("jxr") {
                bail!("Input file does not have a .jxr extension: {}", p.display());
            }
            files.push(p);
        } else {
            bail!("Input path does not exist: {}", p.display());
        }
    }

    Ok(files)
}

fn convert(input: &Path, output: &Path, quality: u8) -> Result<()> {
    let input_str = input
        .to_str()
        .with_context(|| format!("Input path is not valid UTF-8: {}", input.display()))?;
    let output_str = output
        .to_str()
        .with_context(|| format!("Output path is not valid UTF-8: {}", output.display()))?;

    info!("Decoding {}...", input.display());
    let hdr_image = decode::decode_jxr(input_str)?;

    info!("Encoding Ultra HDR...");
    encode::encode_ultra_hdr(&hdr_image, quality as i32, output_str)?;

    info!("Saved to {}", output.display());
    Ok(())
}

fn default_output_path(input: &Path) -> Result<PathBuf> {
    Ok(input.with_extension("jpg"))
}
