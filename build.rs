use image::{Rgba, RgbaImage};
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=assets/icons/iconmain.ico");
    println!("cargo:rerun-if-changed=portalgram.rc");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("portalgram.rc", embed_resource::NONE)
            .manifest_required()
            .expect("Windows application icon");
    }
    println!("cargo:rerun-if-env-changed=TDESKTOP_SOURCE");
    let source = PathBuf::from(std::env::var_os("TDESKTOP_SOURCE").unwrap_or_else(|| "..".into()));
    let output = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    for (index, name) in ["iconmain", "1", "2", "3", "4", "5"]
        .into_iter()
        .enumerate()
    {
        let file = format!("assets/icons/{name}.ico");
        println!("cargo:rerun-if-changed={file}");
        let brand = std::fs::read(file).unwrap();
        let count = u16::from_le_bytes(brand[4..6].try_into().unwrap()) as usize;
        let mut entries = Vec::new();
        for entry in (0..count).map(|i| 6 + i * 16) {
            let start =
                u32::from_le_bytes(brand[entry + 12..entry + 16].try_into().unwrap()) as usize;
            let length =
                u32::from_le_bytes(brand[entry + 8..entry + 12].try_into().unwrap()) as usize;
            let mut round = image::load_from_memory(&brand[start..start + length])
                .unwrap()
                .into_rgba8();
            let radius = round.width() as f32 / 2.;
            for (x, y, pixel) in round.enumerate_pixels_mut() {
                let coverage = (radius + 0.5
                    - (x as f32 + 0.5 - radius).hypot(y as f32 + 0.5 - radius))
                .clamp(0., 1.);
                pixel[3] = (f32::from(pixel[3]) * coverage).round() as u8;
            }
            let edge = round.width();
            let mut png = std::io::Cursor::new(Vec::new());
            round.write_to(&mut png, image::ImageFormat::Png).unwrap();
            if edge == 256 {
                std::fs::write(
                    output.join(format!("artwork_{index}_round.png")),
                    png.get_ref(),
                )
                .unwrap();
            }
            entries.push((edge, png.into_inner()));
        }
        let mut ico = vec![0, 0, 1, 0, entries.len() as u8, 0];
        let mut offset = 6 + entries.len() as u32 * 16;
        for (edge, png) in &entries {
            ico.extend([*edge as u8, *edge as u8, 0, 0, 1, 0, 32, 0]);
            ico.extend((png.len() as u32).to_le_bytes());
            ico.extend(offset.to_le_bytes());
            offset += png.len() as u32;
        }
        for (_, png) in entries {
            ico.extend(png);
        }
        std::fs::write(output.join(format!("artwork_{index}_round.ico")), ico).unwrap();
    }
    for name in [
        "OpenSans-Regular.ttf",
        "OpenSans-SemiBold.ttf",
        "OpenSans-Italic.ttf",
        "OpenSans-SemiBoldItalic.ttf",
    ] {
        let font = source.join("Telegram/lib_ui/fonts").join(name);
        println!("cargo:rerun-if-changed={}", font.display());
        std::fs::copy(font, output.join(name)).expect("Telegram Desktop font");
    }
    for path in [
        "Telegram/lib_ui/ui/basic.style",
        "Telegram/SourceFiles/ui/chat/chat.style",
        "Telegram/SourceFiles/chat_helpers/chat_helpers.style",
    ] {
        println!("cargo:rerun-if-changed={}", source.join(path).display());
    }
    let basic = std::fs::read_to_string(source.join("Telegram/lib_ui/ui/basic.style")).unwrap();
    let chat =
        std::fs::read_to_string(source.join("Telegram/SourceFiles/ui/chat/chat.style")).unwrap();
    let controls = std::fs::read_to_string(
        source.join("Telegram/SourceFiles/chat_helpers/chat_helpers.style"),
    )
    .unwrap();
    let atom = |text: &str, key: &str| {
        text.lines()
            .find_map(|line| {
                line.strip_prefix(&format!("{key}:"))
                    .map(|v| v.split(';').next().unwrap().trim().to_owned())
            })
            .unwrap()
    };
    let number = |text: String| text.trim_end_matches("px").parse::<f32>().unwrap();
    let pair = atom(&controls, "historySendSize");
    let dimensions = pair
        .trim_start_matches("size(")
        .trim_end_matches(')')
        .split(',')
        .map(|v| number(v.trim().to_owned()))
        .collect::<Vec<_>>();
    let window_style =
        std::fs::read_to_string(source.join("Telegram/SourceFiles/window/window.style")).unwrap();
    println!(
        "cargo:rerun-if-changed={}",
        source
            .join("Telegram/SourceFiles/window/window.style")
            .display()
    );
    let values = [
        (
            "FILTERS_WIDTH",
            number(atom(&window_style, "windowFiltersWidth")),
        ),
        ("FONT_SIZE", number(atom(&basic, "fsize"))),
        ("BUTTON_WIDTH", dimensions[0]),
        ("BUTTON_HEIGHT", dimensions[1]),
        ("SEND_RIGHT", number(atom(&controls, "historySendRight"))),
        (
            "SEND_PADDING",
            number(atom(&controls, "historySendPadding")),
        ),
        (
            "FIELD_HEIGHT",
            dimensions[1] - 2. * number(atom(&controls, "historySendPadding")),
        ),
        (
            "FIELD_MAX_HEIGHT",
            number(atom(&controls, "historyComposeFieldMaxHeight")),
        ),
        ("DATE_SPACE", number(atom(&chat, "msgDateSpace"))),
        (
            "DATE_DELTA_X",
            number(
                atom(&chat, "msgDateDelta")
                    .trim_start_matches("point(")
                    .split(',')
                    .next()
                    .unwrap()
                    .trim()
                    .to_owned(),
            ),
        ),
        (
            "SEND_STATE_SPACE",
            number(atom(&chat, "historySendStateSpace")),
        ),
        (
            "HISTORY_BOTTOM",
            number(atom(&chat, "historyPaddingBottom")),
        ),
        ("WAVE_BAR", number(atom(&chat, "msgWaveformBar"))),
        ("WAVE_SKIP", number(atom(&chat, "msgWaveformSkip"))),
        ("WAVE_MIN", number(atom(&chat, "msgWaveformMin"))),
        ("WAVE_MAX", number(atom(&chat, "msgWaveformMax"))),
        ("BUBBLE_RADIUS", number(atom(&chat, "bubbleRadiusLarge"))),
        ("MESSAGE_MAX_WIDTH", number(atom(&chat, "msgMaxWidth"))),
    ];
    let generated = values
        .iter()
        .map(|(name, value)| format!("pub const {name}:f32={value:?};\n"))
        .collect::<String>();
    std::fs::write(output.join("chat_metrics.rs"), generated).unwrap();
    let data = source.join("Telegram/SourceFiles/countries/countries_instance.cpp");
    println!("cargo:rerun-if-changed={}", data.display());
    let contents = std::fs::read_to_string(data).expect("Country catalog");
    let mut rows = String::new();
    for line in contents
        .lines()
        .filter(|l| l.trim().starts_with("{ \"") && l.contains("CallingCodeInfo{"))
    {
        let fields: Vec<_> = line.split('"').collect();
        let prefix = line
            .split_once("CallingCodeInfo{")
            .unwrap()
            .1
            .split('"')
            .nth(1)
            .unwrap();
        rows.push_str(&format!("{}\t{}\t{}\n", fields[1], fields[3], prefix));
    }
    assert!(rows.lines().count() >= 231);
    std::fs::write(output.join("countries.tsv"), rows).unwrap();
    let filter_source = source.join("Telegram/SourceFiles/ui/filter_icons.cpp");
    let filter_styles = source.join("Telegram/SourceFiles/ui/filter_icons.style");
    println!("cargo:rerun-if-changed={}", filter_source.display());
    println!("cargo:rerun-if-changed={}", filter_styles.display());
    let symbols = std::fs::read_to_string(filter_source)
        .unwrap()
        .lines()
        .take_while(|line| line.trim() != "};")
        .filter_map(|line| {
            line.trim()
                .strip_prefix("&st::folders")
                .map(|name| name.trim_end_matches(',').to_owned())
        })
        .filter(|name| {
            !name.ends_with("Active") && !name.starts_with("Tabs") && !name.starts_with("Userpic")
        })
        .collect::<Vec<_>>();
    let styles = std::fs::read_to_string(filter_styles).unwrap();
    let filter_paths = symbols
        .iter()
        .map(|symbol| {
            styles
                .lines()
                .find(|line| line.starts_with(&format!("folders{symbol}:")))
                .unwrap()
                .split('"')
                .nth(1)
                .unwrap()
                .to_owned()
        })
        .collect::<Vec<_>>();
    let filters = (0..symbols.len())
        .flat_map(|i| {
            [
                (format!("filter_{i}"), 0x8393a3ff_u32),
                (format!("filter_active_{i}"), 0x5eb5f7ff_u32),
            ]
        })
        .collect::<Vec<_>>();
    let mut generated = String::from("vec![");
    for i in 0..symbols.len() {
        generated.push_str(&format!(
            "[mask!(\"filter_{i}\"),mask!(\"filter_active_{i}\")],"
        ));
    }
    generated.push(']');
    std::fs::write(output.join("filter_icons.rs"), generated).unwrap();
    for (name, color) in [
        ("title_button_minimize", 0x576673ff_u32),
        ("title_button_maximize", 0x576673ff),
        ("title_button_restore", 0x576673ff),
        ("title_button_close", 0x576673ff),
        ("bubble_tail_out", 0x2b5278ff),
        ("bubble_tail_in", 0x182533ff),
        ("row_profile", 0x6c7883ff),
        ("kit_profile", 0x6c7883ff),
        ("kit_dialog_sending_active", 0xffffffff),
        ("kit_dialog_received_active", 0xffffffff),
        ("kit_dialog_sent_active", 0xffffffff),
        ("kit_dialog_sending", 0x6ab3f5ff),
        ("kit_dialog_received", 0x6ab3f4ff),
        ("kit_dialog_sent", 0x6ab3f4ff),
        ("slide_shadow", 0x000000ff),
        ("kit_name_show", 0x6c7883ff),
        ("kit_phone", 0x6c7883ff),
        ("kit_saved_messages", 0x6c7883ff),
        ("kit_news-24x24", 0x6c7883ff),
        ("kit_wallet-24x24", 0x6c7883ff),
        ("kit_info_notifications", 0x6c7883ff),
        ("kit_lock", 0x6c7883ff),
        ("kit_chat_bubble", 0x6c7883ff),
        ("kit_show_in_folder", 0x6c7883ff),
        ("kit_manage", 0x6c7883ff),
        ("kit_unmute", 0x6c7883ff),
        ("kit_power_usage", 0x6c7883ff),
        ("kit_translate", 0x6c7883ff),
        ("kit_show_in_chat", 0x6c7883ff),
        ("kit_premium", 0x6c7883ff),
        ("kit_star", 0x6c7883ff),
        ("kit_gift_premium", 0x6c7883ff),
        ("kit_shop", 0x6c7883ff),
        ("kit_faq", 0x6c7883ff),
        ("kit_emoji_objects", 0x6c7883ff),
        ("kit_settings", 0x6c7883ff),
        ("kit_colors", 0x6c7883ff),
        ("kit_channel", 0x6c7883ff),
        ("kit_groups", 0x6c7883ff),
        ("kit_signed", 0x6c7883ff),
        ("kit_night_mode", 0x6c7883ff),
        ("kit_add_account", 0x6c7883ff),
        ("kit_sidebar_menu", 0x8393a3ff),
        ("kit_settings_add", 0xfffff4ff),
        ("kit_edit", 0x6c7883ff),
        ("kit_leave", 0xe85a5aff),
        ("kit_info_back", 0x6c7883ff),
        ("kit_info_close", 0x6c7883ff),
        ("kit_top_bar_search", 0x6c7883ff),
        ("kit_title_menu_dots", 0x6c7883ff),
        ("row_groups", 0x6c7883ff),
        ("row_channel", 0x6c7883ff),
        ("row_name_show", 0x6c7883ff),
        ("row_phone", 0x6c7883ff),
        ("row_saved_messages", 0x6c7883ff),
        ("row_settings", 0x6c7883ff),
        ("round_mute", 0xefefefff),
        ("white_sent", 0xffffffff),
        ("white_received", 0xffffffff),
        ("white_sending", 0xffffffff),
        ("voice_to_text", 0x5288b8ff),
        ("history_sent", 0x6ab3f7ff),
        ("receipt_sending", 0x7da8d5ff),
        ("history_received", 0x6ab3f7ff),
        ("history_file_play", 0xffffffff),
        ("history_file_pause", 0xffffffff),
        ("input_attach", 0x6c7883ff),
        ("input_smile_face", 0x6c7883ff),
        ("input_record", 0x6c7883ff),
        ("input_send", 0x6ab3f3ff),
        ("dialogs_menu", 0x72879bff),
        ("box_button_back", 0x72879bff),
        ("intro_country_dropdown", 0x72879bff),
        ("left", 0x3b7cbdff_u32),
        ("right", 0x3b7cbdff),
        ("plane_trace", 0x3870a8ff),
        ("plane_inner", 0xced9e2ff),
        ("plane_outer", 0x97a9b5ff),
        ("plane_top", 0xffffffff),
    ]
    .into_iter()
    .chain(filters.iter().map(|(name, color)| (name.as_str(), *color)))
    {
        let path = if let Some(index) = name.strip_prefix("filter_") {
            let index = index
                .strip_prefix("active_")
                .unwrap_or(index)
                .parse::<usize>()
                .unwrap();
            source.join(format!(
                "Telegram/Resources/icons/{}.png",
                filter_paths[index]
            ))
        } else if let Some(state) = name.strip_prefix("kit_dialog_") {
            source.join(format!(
                "Telegram/Resources/icons/dialogs/dialogs_{}.png",
                state.trim_end_matches("_active")
            ))
        } else if name == "kit_news-24x24" {
            source.join("Telegram/Resources/icons/menu/news.svg")
        } else if name == "kit_wallet-24x24" {
            source.join("Telegram/Resources/icons/menu/wallet.svg")
        } else if name == "kit_title_menu_dots" {
            source.join("Telegram/lib_ui/icons/title_menu_dots.png")
        } else if let Some(icon) = name.strip_prefix("kit_") {
            let icon = match icon {
                "settings_add" => "settings/add",
                "sidebar_menu" => "dialogs/dialogs_menu",
                "emoji_objects" => "emoji/emoji_objects",
                "info_back" => "info/info_back",
                "info_close" => "info/info_close",
                "top_bar_search" => "top_bar_search",
                "title_menu_dots" => "title_menu_dots",
                _ => "",
            };
            if icon.is_empty() {
                source.join(format!("Telegram/Resources/icons/menu/{}.png", &name[4..]))
            } else {
                source.join(format!("Telegram/Resources/icons/{icon}.png"))
            }
        } else if name == "slide_shadow" {
            source.join("Telegram/lib_ui/icons/slide_shadow.png")
        } else if name.starts_with("title_button_") || name == "box_button_back" {
            source.join(format!("Telegram/lib_ui/icons/{name}.png"))
        } else if name.starts_with("bubble_tail_") {
            source.join("Telegram/Resources/icons/bubble_tail.png")
        } else if name.starts_with("history_file_")
            || name == "history_received"
            || name == "history_sent"
        {
            source.join(format!("Telegram/Resources/icons/{name}.png"))
        } else if let Some(icon) = name.strip_prefix("row_") {
            source.join(format!("Telegram/Resources/icons/menu/{icon}.png"))
        } else if name == "round_mute" {
            source.join("Telegram/Resources/icons/volume_mute.png")
        } else if let Some(state) = name.strip_prefix("white_") {
            if state == "sending" {
                source.join("Telegram/Resources/icons/dialogs/dialogs_sending.png")
            } else {
                source.join(format!("Telegram/Resources/icons/history_{state}.png"))
            }
        } else if name == "voice_to_text" {
            source.join("Telegram/Resources/icons/chat/voice_to_text.png")
        } else if name == "receipt_sending" {
            source.join("Telegram/Resources/icons/dialogs/dialogs_sending.png")
        } else if name.starts_with("input_") {
            source.join(format!("Telegram/Resources/icons/chat/{name}.png"))
        } else if name == "dialogs_menu" {
            source.join("Telegram/Resources/icons/dialogs/dialogs_menu.png")
        } else if name == "menu_settings" {
            source.join("Telegram/Resources/icons/menu_settings.png")
        } else if name.starts_with("intro_") {
            source.join(format!("Telegram/Resources/icons/{name}.png"))
        } else {
            source.join(format!("Telegram/Resources/icons/intro_{name}@2x.png"))
        };
        let catalog =
            if let Ok(relative) = path.strip_prefix(source.join("Telegram/Resources/icons")) {
                PathBuf::from("assets/tdesktop/icons/app").join(relative)
            } else {
                PathBuf::from("assets/tdesktop/icons/ui").join(
                    path.strip_prefix(source.join("Telegram/lib_ui/icons"))
                        .unwrap(),
                )
            };
        let cover = [
            "left",
            "right",
            "plane_trace",
            "plane_inner",
            "plane_outer",
            "plane_top",
        ]
        .contains(&name);
        for scale in 1..=if cover { 1 } else { 3 } {
            let candidate = if scale == 1 {
                catalog.clone()
            } else {
                let stem = catalog.file_stem().unwrap().to_string_lossy();
                catalog.with_file_name(format!("{stem}@{scale}x.png"))
            };
            let input = if candidate.exists() {
                candidate
            } else {
                catalog.clone()
            };
            println!("cargo:rerun-if-changed={}", input.display());
            let mask = if input.extension().is_some_and(|ext| ext == "svg") {
                let svg = std::fs::read(input).unwrap();
                let tree =
                    resvg::usvg::Tree::from_data(&svg, &resvg::usvg::Options::default()).unwrap();
                let edge = 24 * scale;
                let mut pixels = resvg::tiny_skia::Pixmap::new(edge, edge).unwrap();
                let transform = resvg::tiny_skia::Transform::from_scale(
                    edge as f32 / tree.size().width(),
                    edge as f32 / tree.size().height(),
                );
                resvg::render(&tree, transform, &mut pixels.as_mut());
                image::GrayImage::from_fn(edge, edge, |x, y| {
                    image::Luma([pixels.pixel(x, y).unwrap().alpha()])
                })
            } else {
                image::open(input)
                    .expect("Telegram Desktop UI mask")
                    .into_luma8()
            };
            let mut pixels = color.to_be_bytes();
            let opacity = u16::from(pixels[3]);
            let mut icon = RgbaImage::from_fn(mask.width(), mask.height(), |x, y| {
                pixels[3] = ((u16::from(mask.get_pixel(x, y)[0]) * opacity + 127) / 255) as u8;
                Rgba(pixels)
            });
            if name == "bubble_tail_out" {
                icon = image::imageops::flip_horizontal(&icon);
            }
            let suffix = if scale == 1 {
                String::new()
            } else {
                format!("@{scale}x")
            };
            icon.save(output.join(format!("{name}{suffix}.png")))
                .expect("Write UI mask");
        }
    }
}
