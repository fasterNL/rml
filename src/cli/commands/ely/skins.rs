use std::path::PathBuf;

use clap::builder::{PossibleValuesParser, TypedValueParser};
use clap::{Args, Subcommand, ValueEnum};
use musutils::types::Status;
use rmlib::extra::ely::skins::{
    ApplyResult, ElySkins, SkinEdit, SkinFilter, SkinFormat, SkinInfo, SkinKind, SkinPage,
    SkinSort, SkinType, png_dimensions, save_png,
};
use serde_json::{Value, json};

use super::{Context, clean};
use crate::cli::fail;

#[derive(Subcommand)]
pub enum SkinsCommands {
    /// Browse the public catalogue with filters
    List {
        #[command(flatten)]
        filter: FilterArgs,
        #[arg(long, value_name = "NICK", help = "Only skins uploaded by this user")]
        uploader: Option<String>,
    },
    /// List skins uploaded by your account
    Mine(FilterArgs),
    /// List skins saved by your account
    Stored(FilterArgs),
    /// Suggest existing tags
    Tags { term: String },
    /// Suggest users
    Users { term: String },
    /// Show a skin
    Info { id: u64 },
    /// Download a skin texture as PNG
    Download {
        id: u64,
        #[arg(
            short,
            long,
            value_name = "FILE",
            help = "Output file (default: s<ID>.png)"
        )]
        output: Option<PathBuf>,
        #[arg(
            long,
            value_enum,
            default_value = "original",
            help = "convert = legacy 64x32 (slim skins may stay 64x64)"
        )]
        format: Format,
        #[arg(short, long, help = "Overwrite an existing file")]
        force: bool,
    },
    /// Upload a PNG skin
    Upload {
        file: PathBuf,
        #[command(flatten)]
        confirm: Confirm,
    },
    /// Edit a skin you uploaded; omitted fields keep their values
    Edit(EditArgs),
    /// Permanently delete a skin you uploaded
    Delete {
        id: u64,
        #[command(flatten)]
        confirm: Confirm,
    },
    /// Wear a skin from the catalogue
    Apply {
        #[arg(value_parser = clap::value_parser!(u64).range(1..))]
        id: u64,
        #[command(flatten)]
        confirm: Confirm,
    },
    /// Take off the current skin
    Takeoff(Confirm),
}

#[derive(Args)]
pub struct Confirm {
    #[arg(
        short,
        long,
        help = "Do it; without this flag the change is only shown"
    )]
    yes: bool,
}

#[derive(Args)]
pub struct FilterArgs {
    #[arg(short, long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..), help = "Page number, 40 skins per page")]
    page: u32,
    #[arg(
        short,
        long,
        value_enum,
        help = "best (site default) or time (newest first)"
    )]
    sort: Option<Sort>,
    #[arg(
        short = 't',
        long = "type",
        value_enum,
        help = "old = 64x32, new = 64x64 classic, slim = 64x64 slim"
    )]
    skin_type: Option<Type>,
    #[arg(short, long, value_parser = kind_parser(), ignore_case = true, help = "Category")]
    kind: Option<SkinKind>,
    #[arg(long, value_name = "HEX", help = "Main color, e.g. 935614")]
    color: Option<String>,
    #[arg(long, help = "Match any of the tags; can be repeated")]
    tag: Vec<String>,
    #[arg(long, help = "Include sensitive content")]
    sensitive: bool,
}

#[derive(Args)]
pub struct EditArgs {
    id: u64,
    #[arg(long, help = "Name, up to 50 characters")]
    name: Option<String>,
    #[arg(long, help = "Description, up to 500 characters")]
    description: Option<String>,
    #[arg(long, value_parser = kind_parser(), ignore_case = true, help = "Category")]
    kind: Option<SkinKind>,
    #[arg(long, value_name = "HEX", help = "Main color, e.g. 3c8c78")]
    color: Option<String>,
    #[arg(
        long,
        value_name = "A,B",
        help = "Up to 5 comma-separated tags; replaces the current ones"
    )]
    tags: Option<String>,
    #[arg(long, value_enum, help = "Arm model")]
    model: Option<Model>,
    #[command(flatten)]
    confirm: Confirm,
}

#[derive(Clone, Copy, ValueEnum)]
enum Sort {
    Best,
    Time,
}
#[derive(Clone, Copy, ValueEnum)]
enum Type {
    Old,
    New,
    Slim,
}
#[derive(Clone, Copy, ValueEnum)]
pub enum Format {
    Original,
    Convert,
}
#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum Model {
    Classic,
    Slim,
}

/// The filter in the words of `list`, `mine` or `stored`, the first being that
/// name. `None` if they ask for more than a list, such as JSON.
#[cfg(feature = "tui")]
pub fn filter_of(words: &[std::ffi::OsString]) -> Option<SkinFilter> {
    #[derive(clap::Parser)]
    struct Browse {
        #[command(flatten)]
        filter: FilterArgs,
        #[arg(long)]
        uploader: Option<String>,
    }
    let browse = <Browse as clap::Parser>::try_parse_from(words).ok()?;
    let mut filter = SkinFilter::from(browse.filter);
    filter.uploader = browse.uploader;
    Some(filter)
}

fn kind_parser() -> impl TypedValueParser<Value = SkinKind> {
    PossibleValuesParser::new(SkinKind::NAMES).try_map(|name| name.parse::<SkinKind>())
}

impl From<FilterArgs> for SkinFilter {
    fn from(args: FilterArgs) -> Self {
        Self {
            page: args.page,
            sort: args.sort.map(|sort| match sort {
                Sort::Best => SkinSort::Best,
                Sort::Time => SkinSort::Time,
            }),
            skin_type: args.skin_type.map(|skin_type| match skin_type {
                Type::Old => SkinType::Old,
                Type::New => SkinType::New,
                Type::Slim => SkinType::Slim,
            }),
            kind: args.kind,
            tags: args.tag,
            color: args.color,
            uploader: None,
            sensitive: args.sensitive,
        }
    }
}

fn model(is_slim: bool) -> &'static str {
    if is_slim { "slim" } else { "classic" }
}

fn print_page(page: &SkinPage) {
    if page.items.is_empty() {
        println!("no skins.");
        return;
    }
    println!(
        "\n--- Ely.by skins: {} (page {} of {}) ---",
        page.total_items, page.current, page.last
    );
    for skin in &page.items {
        println!(
            "- {} [{}] worn by {}, saved {}  {}",
            skin.id,
            model(skin.is_slim),
            skin.count_wearers,
            skin.count_cubes,
            clean(&skin.tags.join(", "))
        );
    }
    println!();
}

fn print_skin(skin: &SkinInfo) {
    let kind = skin.kind.and_then(SkinKind::from_id);
    let uploader = skin.uploader.as_ref().map(|u| u.nickname.as_str());
    println!("id: {}", skin.id);
    println!("name: {}", clean(skin.name.as_deref().unwrap_or("")));
    println!(
        "description: {}",
        clean(skin.description.as_deref().unwrap_or(""))
    );
    println!("uploader: {}", clean(uploader.unwrap_or("unknown")));
    println!("model: {}", model(skin.is_slim));
    println!("kind: {}", kind.map_or("unknown", SkinKind::name));
    println!("tags: {}", clean(&skin.tags.join(", ")));
    println!("color: {}", clean(skin.color.as_deref().unwrap_or("none")));
    println!(
        "worn: {}, saved: {}, views: {}, comments: {}",
        skin.count_wearers, skin.count_cubes, skin.count_views_total, skin.count_comments
    );
    println!(
        "texture: {}",
        clean(skin.skin_url.as_deref().unwrap_or("none"))
    );
}

fn print_dry_run(context: &Context, action: &str, data: Value) {
    let value = json!({"dry_run": true, "action": action, "data": data});
    context.print(&value, |_| {
        println!("would {action}:");
        for (key, value) in data.as_object().into_iter().flatten() {
            let value = value
                .as_str()
                .map_or_else(|| value.to_string(), str::to_owned);
            println!("  {key}: {}", clean(&value));
        }
        println!("nothing was changed; repeat with --yes to do it");
    });
}

fn print_applied(result: &ApplyResult) {
    let name = |id: Option<u64>| id.map_or("none".to_string(), |id| id.to_string());
    println!(
        "{}: skin changed: {} -> {}",
        Status::Ok.as_auto_colored_str(),
        name(result.previous),
        name(result.current)
    );
}

pub async fn handle(command: SkinsCommands, context: &Context) {
    let public = ElySkins::anonymous();
    match command {
        SkinsCommands::List { filter, uploader } => {
            let filter = SkinFilter {
                uploader,
                ..filter.into()
            };
            let page = public.list(&filter).await.unwrap_or_else(|e| fail(e));
            context.print(&page, print_page);
        }
        SkinsCommands::Mine(filter) => {
            let page = context.account().mine(&filter.into()).await;
            context.print(&page.unwrap_or_else(|e| fail(e)), print_page);
        }
        SkinsCommands::Stored(filter) => {
            let page = context.account().stored(&filter.into()).await;
            context.print(&page.unwrap_or_else(|e| fail(e)), print_page);
        }
        SkinsCommands::Tags { term } => {
            let tags = public.tags(&term).await.unwrap_or_else(|e| fail(e));
            context.print(&tags, |tags| {
                for tag in tags {
                    println!("{}", clean(tag));
                }
            });
        }
        SkinsCommands::Users { term } => {
            let users = public.users(&term).await.unwrap_or_else(|e| fail(e));
            context.print(&users, |users| {
                for user in users {
                    println!("{}", clean(&user.nickname));
                }
            });
        }
        SkinsCommands::Info { id } => {
            let skin = public.info(id).await.unwrap_or_else(|e| fail(e));
            context.print(&skin, print_skin);
        }
        SkinsCommands::Download {
            id,
            output,
            format,
            force,
        } => {
            let path = output.unwrap_or_else(|| format!("s{id}.png").into());
            let format = match format {
                Format::Original => SkinFormat::Original,
                Format::Convert => SkinFormat::Convert,
            };
            let bytes = public
                .download(id, format)
                .await
                .unwrap_or_else(|e| fail(e));
            save_png(&path, &bytes, force)
                .unwrap_or_else(|e| fail(format_args!("{e} (use --force to overwrite)")));
            context.print(&json!({"path": path, "bytes": bytes.len()}), |_| {
                println!("{}", path.display());
            });
        }
        SkinsCommands::Upload { file, confirm } => upload(file, confirm.yes, context).await,
        SkinsCommands::Edit(args) => edit(args, context).await,
        SkinsCommands::Delete { id, confirm } => {
            let account = context.account();
            if !confirm.yes {
                let skin = account.prepare_delete(id).await.unwrap_or_else(|e| fail(e));
                let data = json!({"id": id, "name": skin.name, "wearers": skin.count_wearers});
                return print_dry_run(context, "permanently delete the skin", data);
            }
            let skin = account.delete(id).await.unwrap_or_else(|e| fail(e));
            context.print(&json!({"deleted": skin.id}), |_| {
                println!(
                    "{}: skin {} deleted",
                    Status::Ok.as_auto_colored_str(),
                    skin.id
                );
            });
        }
        SkinsCommands::Apply { id, confirm } => wear(Some(id), confirm.yes, context).await,
        SkinsCommands::Takeoff(confirm) => wear(None, confirm.yes, context).await,
    }
}

async fn upload(file: PathBuf, yes: bool, context: &Context) {
    let png = std::fs::read(&file)
        .unwrap_or_else(|e| fail(format_args!("failed to read {}: {e}", file.display())));
    let (width, height) = png_dimensions(&png).unwrap_or_else(|e| fail(e));
    if (width, height) != (64, 64) && (width, height) != (64, 32) {
        eprintln!(
            "{}: the image is {width}x{height}; Ely.by may reject it",
            Status::Warn.as_auto_colored_str()
        );
    }
    if !yes {
        let data = json!({"file": file, "bytes": png.len(), "size": format!("{width}x{height}")});
        return print_dry_run(context, "upload the skin", data);
    }
    let result = context
        .account()
        .upload(png)
        .await
        .unwrap_or_else(|e| fail(e));
    if !result.mine {
        eprintln!(
            "{}: this image already belongs to another user; you can wear it but not edit it",
            Status::Warn.as_auto_colored_str()
        );
    }
    context.print(&result, |result| print_skin(&result.skin));
}

async fn edit(args: EditArgs, context: &Context) {
    let change = SkinEdit {
        name: args.name,
        description: args.description,
        kind: args.kind,
        color: args.color,
        tags: args.tags.map(|tags| {
            tags.split(',')
                .map(str::trim)
                .filter(|tag| !tag.is_empty())
                .map(str::to_owned)
                .collect()
        }),
        slim: args.model.map(|model| model == Model::Slim),
    };
    let account = context.account();
    if !args.confirm.yes {
        let fields = account
            .prepare_edit(args.id, &change)
            .await
            .unwrap_or_else(|e| fail(e));
        return print_dry_run(context, "save the skin as", json!(fields));
    }
    let skin = account
        .edit(args.id, &change)
        .await
        .unwrap_or_else(|e| fail(e));
    context.print(&skin, print_skin);
}

/// Wear a skin, or take the current one off when `id` is `None`.
async fn wear(id: Option<u64>, yes: bool, context: &Context) {
    let account = context.account();
    if !yes {
        let current = account.whoami().await.unwrap_or_else(|e| fail(e)).skin_id();
        let data = json!({"current": current, "new": id});
        return print_dry_run(context, "change the skin", data);
    }
    let result = match id {
        Some(id) => account.apply(id).await,
        None => account.takeoff().await,
    };
    context.print(&result.unwrap_or_else(|e| fail(e)), print_applied);
}
