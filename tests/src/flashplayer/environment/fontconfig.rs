use anyhow::{Context, bail};
use ruffle_test_framework::test::{Font, Test};
use std::fmt::Write;
use std::fs;
use std::path::{Path, PathBuf};

/// Creates a Fontconfig configuration with the device fonts defined by the test,
/// and returns its path.
///
/// Flash Player won't see any other fonts, so that its output doesn't depend on
/// fonts installed in the system. Returns [`None`] if the test doesn't define any
/// fonts, in which case system fonts are used.
///
/// TODO: Some tests expect that there are other fonts, which provide glyphs
///       missing from the fonts of the test, or are used for unknown names:
///       `fonts/device_font_list` and `fonts/device_font_name_case`. They
///       shouldn't depend on that.
pub fn create_config(test: &Test, dir: &Path) -> anyhow::Result<Option<PathBuf>> {
    let fonts = test.fonts()?;
    if fonts.is_empty() {
        return Ok(None);
    }

    let fonts_dir = dir.join("fonts");
    fs::create_dir_all(&fonts_dir)?;
    let mut rules = String::new();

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
