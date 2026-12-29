use fluent_bundle::{FluentArgs, FluentBundle, FluentResource};
use unic_langid::LanguageIdentifier;

use crate::loader::LocaleCatalog;

#[must_use]
pub fn build_fallback_chain(requested: &str) -> Vec<String> {
    let mut chain = Vec::new();
    let normalized = requested.trim().to_lowercase();
    if !normalized.is_empty() {
        chain.push(normalized.clone());
        if let Some((base, _)) = normalized.split_once(['-', '_'])
            && !chain.iter().any(|x| x == base)
        {
            chain.push(base.to_owned());
        }
    }
    if !chain.iter().any(|x| x == "en") {
        chain.push("en".to_owned());
    }
    chain
}

#[must_use]
pub fn format_with_fallback(
    catalog: &LocaleCatalog,
    locale_tag: &str,
    key: &str,
    args: Option<&FluentArgs<'_>>,
) -> String {
    for tag in build_fallback_chain(locale_tag) {
        let source = catalog.get_source(&tag);
        if let Some(src) = source
            && let Some(rendered) = format_single_bundle(&tag, src, key, args)
        {
            return rendered;
        }
        // A partial profile translation overrides the bundled locale. For
        // keys added in a newer build, try the same language before English.
        if let Some(base) = crate::loader::builtin(&tag)
            && source != Some(base)
            && let Some(rendered) = format_single_bundle(&tag, base, key, args)
        {
            return rendered;
        }
    }
    key.to_owned()
}

fn format_single_bundle(
    tag: &str,
    ftl_source: &str,
    key: &str,
    args: Option<&FluentArgs<'_>>,
) -> Option<String> {
    let lang: LanguageIdentifier = tag.parse().unwrap_or_else(|_| "en".parse().unwrap());
    let mut bundle = FluentBundle::new(vec![lang]);
    let res = FluentResource::try_new(ftl_source.to_owned()).ok()?;
    bundle.add_resource(res).ok()?;
    let msg = bundle.get_message(key)?;
    let pattern = msg.value()?;
    let mut errors = Vec::new();
    let formatted = bundle.format_pattern(pattern, args, &mut errors);
    Some(formatted.into_owned())
}
