use crate::flashplayer::config::FlashPlayerDefinition;
use anyhow::{Context, bail};
use ruffle_test_framework::test::{Font, Test};
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

/// A font without any visible glyphs and with all metrics set to zero.
///
/// It's used when the test doesn't define any fonts, because Flash Player
/// doesn't run the SWF when there are no fonts at all.
const BLANK_FONT: &[u8] = include_bytes!("blank.ttf");

/// Creates a Fontconfig configuration with the device fonts defined by the test,
/// and returns its path.
///
/// Flash Player won't see any other fonts, so that its output doesn't depend on
/// fonts installed in the system. Returns [`None`] if the test doesn't define any
/// fonts, but needs a default one, in which case system fonts have to be used.
///
/// TODO: Some tests expect that there are other fonts, which provide glyphs
///       missing from the fonts of the test, or are used for unknown names:
///       `fonts/device_font_list` and `fonts/device_font_name_case`. They
///       shouldn't depend on that.
pub fn create_config(
    test: &Test,
    player: &FlashPlayerDefinition,
    dir: &Path,
) -> anyhow::Result<Option<PathBuf>> {
    let fonts = test.fonts()?;
    if fonts.is_empty() && test.options.player_options.with_default_font() {
        return Ok(None);
    }

    let fonts_dir = dir.join("fonts");
    fs::create_dir_all(&fonts_dir)?;
    let mut rules = String::new();

    if fonts.is_empty() {
        fs::write(fonts_dir.join("blank.ttf"), BLANK_FONT)?;
    }
    for (index, font) in fonts.values().enumerate() {
        let path = fonts_dir.join(format!("{index}.ttf"));
        fs::write(&path, &font.bytes)
            .with_context(|| format!("Failed to write font {}", font.family))?;
        let path = path.display().to_string();
        add_font_name(&mut rules, &path, font)?;

        // Flash Player 9 and 10 look for the font of a generic family, and then
        // use the path of its file as the name of the family.
        add_replacement(&mut rules, &path, std::slice::from_ref(&font.family))?;
    }

    add_default_fonts(&mut rules, test)?;
    add_font_sorts(&mut rules, test, player)?;

    let config = format!(
        r#"<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "fonts.dtd">
<fontconfig>
<dir>{}</dir>
<cachedir>{}</cachedir>
{rules}</fontconfig>
"#,
        escape(&fonts_dir.display().to_string()),
        escape(&dir.join("cache").display().to_string()),
    );
    let config_path = dir.join("fonts.conf");
    fs::write(&config_path, config)?;
    Ok(Some(config_path))
}

/// Adds a rule that names the font the way the test does, regardless of what the
/// font file says, as that's what Ruffle does.
fn add_font_name(rules: &mut String, path: &str, font: &Font) -> std::fmt::Result {
    writeln!(
        rules,
        r#"<match target="scan">
<test name="file"><string>{}</string></test>
<edit name="family" mode="assign" binding="strong"><string>{}</string></edit>
<edit name="weight" mode="assign" binding="strong"><const>{}</const></edit>
<edit name="slant" mode="assign" binding="strong"><const>{}</const></edit>
</match>"#,
        escape(path),
        escape(&font.family),
        if font.bold { "bold" } else { "regular" },
        if font.italic { "italic" } else { "roman" },
    )
}

fn add_default_fonts(rules: &mut String, test: &Test) -> anyhow::Result<()> {
    let fonts = &test.options.default_fonts;
    if !fonts.japanese_gothic.is_empty()
        || !fonts.japanese_gothic_mono.is_empty()
        || !fonts.japanese_mincho.is_empty()
    {
        bail!("Japanese default fonts aren't supported in Flash Player");
    }

    // The generic families are the ones Flash Player uses for `_sans`, `_serif`,
    // and `_typewriter`. The other ones are the defaults of text fields.
    add_replacement(rules, "sans-serif", &fonts.sans)?;
    add_replacement(rules, "serif", &fonts.serif)?;
    add_replacement(rules, "Times New Roman", &fonts.serif)?;
    add_replacement(rules, "Times", &fonts.serif)?;
    add_replacement(rules, "monospace", &fonts.typewriter)?;
    Ok(())
}

/// Adds rules that make Flash Player use fallback fonts for missing glyphs.
///
/// Flash Player doesn't ask for fallback fonts of a specific font. It asks for
/// fonts supporting Chinese and Japanese, and uses them for every font. That's
/// why there may be only one fallback font.
fn add_font_sorts(
    rules: &mut String,
    test: &Test,
    player: &FlashPlayerDefinition,
) -> anyhow::Result<()> {
    let mut fallback = None;
    for (query, sort) in test.font_sorts() {
        let mut names = sort.into_iter().map(|font| font.name);
        if names.next().as_ref() != Some(&query.name) {
            bail!(
                "Font sort of '{}' has to start with that font to be supported in Flash Player",
                query.name
            );
        }
        for name in names {
            if fallback.get_or_insert_with(|| name.clone()) != &name {
                bail!("Multiple fallback fonts aren't supported in Flash Player");
            }
        }
    }

    let Some(fallback) = fallback else {
        return Ok(());
    };
    if player.version <= 10 {
        bail!(
            "Font sorts aren't supported in Flash Player {}",
            player.version
        );
    }

    // The languages have to be assigned, appending them has no effect.
    writeln!(
        rules,
        r#"<match target="scan">
<test name="family"><string>{}</string></test>
<edit name="lang" mode="assign" binding="strong"><langset><string>ja</string></langset></edit>
</match>"#,
        escape(&fallback)
    )?;
    Ok(())
}

/// Adds a rule that uses the given fonts, in order, instead of `family`.
fn add_replacement(rules: &mut String, family: &str, fonts: &[String]) -> std::fmt::Result {
    if fonts.is_empty() {
        return Ok(());
    }

    write!(
        rules,
        r#"<match target="pattern">
<test name="family"><string>{}</string></test>
<edit name="family" mode="assign" binding="strong">"#,
        escape(family)
    )?;
    for font in fonts {
        write!(rules, "<string>{}</string>", escape(font))?;
    }
    writeln!(rules, "</edit>\n</match>")
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
