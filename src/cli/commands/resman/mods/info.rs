use std::path::PathBuf;

use clap::Args;
use musutils::types::Status;

use rmlib::extra::resman::mods as rm;

use super::ModsCommonArgs;
use super::list::{parse_fallback, parse_priority, resolve_dir};

#[derive(Args, Debug, Clone)]
pub struct InfoArgs {
    #[arg(help = "Mod id (matched against ModInfo::id)")]
    pub id: Option<String>,

    #[arg(
        long,
        value_name = "FIELDS",
        help = "Comma-separated fields to show (default: all)"
    )]
    pub fields: Option<String>,

    #[arg(
        long,
        value_name = "FORMAT",
        value_enum,
        default_value = "plain",
        help = "Output format: json | table | plain"
    )]
    pub format: super::super::OutputFormat,

    #[command(flatten)]
    pub common: ModsCommonArgs,
}

pub async fn handler(args: InfoArgs) {
    let fields = match args.fields.as_deref().map(rm::parse_fields).transpose() {
        Ok(f) => f,
        Err(e) => {
            crate::cli::fail(e);
        }
    };

    let format = if args.common.json {
        rm::Format::Json
    } else {
        args.format.into()
    };

    let target_path = match resolve_target(&args) {
        Ok(p) => p,
        Err(e) => {
            crate::cli::fail(e);
        }
    };

    let uses_priority =
        args.common.priority.is_some() || args.common.skip || args.common.fallback_fields.is_some();

    if uses_priority {
        let priority = match parse_priority(&args.common) {
            Ok(p) => p,
            Err(e) => {
                crate::cli::fail(e);
            }
        };
        let fallback = match parse_fallback(&args.common) {
            Ok(f) => f,
            Err(e) => {
                crate::cli::fail(e);
            }
        };
        let info = match rm::info_priority(&target_path, &priority, &fallback).await {
            Ok(Some(i)) => i,
            Ok(None) => {
                if matches!(format, rm::Format::Json) {
                    println!("null");
                } else {
                    eprintln!("{}: skipped by fallback policy", Status::Warn.for_stderr());
                }
                return;
            }
            Err(e) => {
                crate::cli::fail(e);
            }
        };
        let value = match fields {
            Some(f) => serde_json::Value::Object(rm::select_fields(&info, &f)),
            None => serde_json::to_value(&info).unwrap_or_default(),
        };
        let out = rm::render_value(&value, format);
        super::super::print_rendered(&out, matches!(format, rm::Format::Json));
        return;
    }

    match rm::info_file_as(&target_path, fields.as_deref(), format) {
        Ok(out) => super::super::print_rendered(&out, matches!(format, rm::Format::Json)),
        Err(e) => crate::cli::fail(e),
    }
}

fn resolve_target(args: &InfoArgs) -> Result<PathBuf, String> {
    if let Some(f) = &args.common.file {
        return Ok(f.clone());
    }
    let dir = resolve_dir(&args.common)?;
    let id = args
        .id
        .as_deref()
        .ok_or_else(|| "mod id is required when --file is not given".to_string())?;
    #[cfg(feature = "server")]
    if args.common.server.is_some() {
        return super::find(&dir, id);
    }
    let found = rm::info_by_id(&dir, id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("mod not found: {id}"))?;
    Ok(found.path)
}
