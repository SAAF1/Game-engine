//! Keeps one game's words out of the engine's public names. Ships, guns and sailors belong in a game or in `sandboxes/`.

use crate::Outcome;
use proc_macro2::{TokenStream, TokenTree};
use std::path::{Path, PathBuf};
use syn::visit::{self, Visit};

const WORDS: [&str; 15] = [
    "ship",
    "brig",
    "boat",
    "cannon",
    "cannonball",
    "gun",
    "gunner",
    "muzzle",
    "broadside",
    "sailor",
    "captain",
    "crew",
    "pirate",
    "deck",
    "overboard",
];

/// Public names that stay for now, and why.
const ALLOWED: [(&str, &str); 1] =
    [("ship_from_render", "in a private module; renamed once the open branches on the water shader are in")];

pub fn check() -> Outcome {
    let crates = concat!(env!("CARGO_MANIFEST_DIR"), "/../crates");
    let mut problems = Vec::new();
    for krate in entries(Path::new(crates))? {
        for file in files(&krate.join("src"), &["rs"])? {
            let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let found = game_words(&text).map_err(|e| format!("{}: {e}", file.display()))?;
            let short = file.strip_prefix(crates).unwrap_or(&file).display().to_string();
            problems.extend(found.iter().map(|name| format!("crates/{short}: `{name}` names a thing from one game")));
        }
    }
    if problems.is_empty() { Ok(()) } else { Err(problems.join("\n")) }
}

pub fn entries(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let read = std::fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let mut paths: Vec<_> = read.filter_map(|entry| Some(entry.ok()?.path())).collect();
    paths.sort();
    Ok(paths)
}

/// Every file in a folder and the folders in it whose name ends in one of `ends`.
pub fn files(folder: &Path, ends: &[&str]) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for path in entries(folder)? {
        if path.is_dir() {
            files.extend(self::files(&path, ends)?);
        } else if path.extension().is_some_and(|end| ends.iter().any(|e| end == *e)) {
            files.push(path);
        }
    }
    Ok(files)
}

/// Public names in a source file that contain one of [`WORDS`]. Comments and private names may say what they like.
fn game_words(text: &str) -> Result<Vec<String>, syn::Error> {
    let mut names = Names::default();
    names.visit_file(&syn::parse_file(text)?);
    let bad = |name: &String| {
        !ALLOWED.iter().any(|(allowed, _)| allowed == name)
            && words(name).iter().any(|word| WORDS.iter().any(|w| word == w || *word == format!("{w}s")))
    };
    Ok(names.0.into_iter().filter(bad).collect())
}

/// `HullFromShip` and `hull_from_ship` are both `hull`, `from`, `ship`.
fn words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut last_small = false;
    for c in name.chars() {
        if c == '_' || (c.is_uppercase() && last_small) {
            words.push(String::new());
        }
        if c != '_' {
            words.last_mut().expect("never empty").extend(c.to_lowercase());
        }
        last_small = c.is_lowercase() || c.is_ascii_digit();
    }
    words
}

#[derive(Default)]
struct Names(Vec<String>);

impl Names {
    fn add(&mut self, seen: &syn::Visibility, name: &syn::Ident) {
        if matches!(seen, syn::Visibility::Public(_)) {
            self.0.push(name.to_string());
        }
    }

    /// `pub use Thing as Cannon`. Without `as`, the name is found where it is made.
    fn add_renamed(&mut self, seen: &syn::Visibility, tree: &syn::UseTree) {
        match tree {
            syn::UseTree::Path(i) => self.add_renamed(seen, &i.tree),
            syn::UseTree::Rename(i) => self.add(seen, &i.rename),
            syn::UseTree::Group(i) => i.items.iter().for_each(|tree| self.add_renamed(seen, tree)),
            syn::UseTree::Name(_) | syn::UseTree::Glob(_) => {}
        }
    }

    /// A macro's body isn't parsed, so this looks for `pub`, perhaps some keywords, and a name.
    fn add_from_macro(&mut self, tokens: TokenStream) {
        const KEYWORDS: [&str; 12] =
            ["fn", "struct", "enum", "union", "trait", "type", "const", "static", "mod", "unsafe", "async", "mut"];
        let mut after_pub = false;
        for token in tokens {
            match token {
                TokenTree::Ident(name) if name == "pub" => after_pub = true,
                TokenTree::Ident(name) if after_pub && KEYWORDS.iter().any(|keyword| name == keyword) => {}
                TokenTree::Ident(name) if after_pub => {
                    self.0.push(name.to_string());
                    after_pub = false;
                }
                TokenTree::Group(group) => {
                    after_pub = false;
                    self.add_from_macro(group.stream());
                }
                _ => after_pub = false,
            }
        }
    }
}

fn only_for_tests(attribute: &syn::Attribute) -> bool {
    attribute.path().is_ident("cfg") && attribute.parse_args::<syn::Path>().is_ok_and(|what| what.is_ident("test"))
}

impl<'a> Visit<'a> for Names {
    fn visit_item(&mut self, item: &'a syn::Item) {
        match item {
            syn::Item::Mod(i) if i.attrs.iter().any(only_for_tests) => return,
            syn::Item::Const(i) => self.add(&i.vis, &i.ident),
            syn::Item::Static(i) => self.add(&i.vis, &i.ident),
            syn::Item::Type(i) => self.add(&i.vis, &i.ident),
            syn::Item::Mod(i) => self.add(&i.vis, &i.ident),
            syn::Item::Fn(i) => self.add(&i.vis, &i.sig.ident),
            syn::Item::Struct(i) => self.add(&i.vis, &i.ident),
            syn::Item::Enum(i) => {
                self.add(&i.vis, &i.ident);
                for variant in &i.variants {
                    self.add(&i.vis, &variant.ident);
                    // Fields of a variant are as public as the enum.
                    variant.fields.iter().filter_map(|f| f.ident.as_ref()).for_each(|name| self.add(&i.vis, name));
                }
            }
            syn::Item::Trait(i) => {
                self.add(&i.vis, &i.ident);
                for part in &i.items {
                    match part {
                        syn::TraitItem::Fn(part) => self.add(&i.vis, &part.sig.ident),
                        syn::TraitItem::Const(part) => self.add(&i.vis, &part.ident),
                        syn::TraitItem::Type(part) => self.add(&i.vis, &part.ident),
                        _ => {}
                    }
                }
            }
            syn::Item::Union(i) => self.add(&i.vis, &i.ident),
            syn::Item::Use(i) => self.add_renamed(&i.vis, &i.tree),
            // Whether a macro is public is told by an attribute or by a `pub use` elsewhere, so each name counts.
            syn::Item::Macro(i) => {
                self.0.extend(i.ident.iter().map(ToString::to_string));
                self.add_from_macro(i.mac.tokens.clone());
            }
            _ => {}
        }
        visit::visit_item(self, item);
    }
    fn visit_field(&mut self, field: &'a syn::Field) {
        if let Some(name) = &field.ident {
            self.add(&field.vis, name);
        }
    }
    fn visit_impl_item_fn(&mut self, function: &'a syn::ImplItemFn) {
        self.add(&function.vis, &function.sig.ident);
    }
    fn visit_impl_item_const(&mut self, constant: &'a syn::ImplItemConst) {
        self.add(&constant.vis, &constant.ident);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_public_names_only() {
        let found = game_words(
            "/// A ship.
            pub struct ShipYard { pub deck: u8, pub decking: u8, guns: u8 }
            struct Sailor { crew: u8 }
            pub enum Event { FireCannon { muzzle: u8 }, Launch }
            pub trait Api { fn crew(&self); }
            impl ShipYard { pub fn relationship(&self) {} pub fn cannons(&self) {} fn brig(&self) {} }",
        );
        assert_eq!(found.unwrap(), ["ShipYard", "deck", "FireCannon", "muzzle", "crew", "cannons"]);
    }

    #[test]
    fn finds_names_made_in_other_ways() {
        let found = game_words(
            "pub use thing::{Thing as Cannon, Thing as Shipping, Brig};
            use thing::Thing as Boat;
            pub trait Api { const GUNS: u8; type Crew; }
            pub union Muzzle { a: u8 }
            macro_rules! pirate { () => { pub const fn sailor() {} fn captain() {} pub(crate) fn boat() {} } }
            make! { pub struct Deck { pub gunner: u8 } }
            #[cfg(test)]
            mod tests { pub fn ship() {} }",
        );
        assert_eq!(found.unwrap(), ["Cannon", "GUNS", "Crew", "Muzzle", "pirate", "sailor", "Deck", "gunner"]);
    }

    #[test]
    fn splits_both_ways_of_writing() {
        assert_eq!(words("HullFromShip2"), ["hull", "from", "ship2"]);
        assert_eq!(words("ship_from_render"), ["ship", "from", "render"]);
    }
}
