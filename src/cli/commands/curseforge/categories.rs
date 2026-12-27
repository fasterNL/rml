use clap::Args;
use rmlib::extra::curseforge::CurseForge;

use super::output;

#[derive(Args, Debug)]
pub struct CategoriesArgs {
    #[arg(
        short = 't',
        long,
        value_enum,
        value_name = "TYPE",
        default_value = "mod",
        help = "Type of the projects they are for"
    )]
    pub r#type: super::ProjectKind,
}

pub async fn handle(client: &CurseForge, args: CategoriesArgs, json: bool) {
    let found = client.categories(Some(args.r#type.into())).await;
    let mut found = found.unwrap_or_else(|e| output::fail(e));
    found.retain(|category| category.is_class != Some(true));
    found.sort_by(|a, b| a.name.cmp(&b.name));
    if json {
        return output::json(&found);
    }
    for category in &found {
        println!("{}\t{}", category.id, output::one_line(&category.name));
    }
}
