use musutils::types::Status;

use crate::shared::menu_entry;

pub fn handle(remove: bool) {
    let ok = Status::Ok.as_colored_str();
    if remove {
        match menu_entry::remove().unwrap_or_else(|e| crate::cli::fail(e)) {
            Some(path) => println!("{ok}: removed {}", path.display()),
            None => println!("{ok}: there is no menu entry of rml"),
        }
    } else {
        let path = menu_entry::install().unwrap_or_else(|e| crate::cli::fail(e));
        println!(
            "{ok}: wrote {}; it starts this program: run this again if you move it",
            path.display()
        );
    }
}
